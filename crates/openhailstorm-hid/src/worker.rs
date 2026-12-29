//! Dedicated single-owner `std::thread` `HardwareWorker` paired with `tokio` event channels,
//! `HotplugWatcher` integration, and deterministic `~90 ms` debounced Live Preview.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc as std_mpsc};
use std::thread;
use std::time::{Duration, Instant};

use openhailstorm_core::domain::{Lighting, MacroLibrary, Profile};
use tokio::sync::mpsc as tokio_mpsc;

use crate::hotplug::{HotplugEvent, HotplugWatcher};
use crate::session::KeyboardSession;
use crate::transport::{Clock, HardwareConnection, HidError, HidTransport};

/// Debounce window for continuous Lighting drags (sliders / color picker).
pub const LIVE_PREVIEW_DEBOUNCE: Duration = Duration::from_millis(90);

const HOTPLUG_POLL_SLICE: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewMode {
    Immediate,
    Debounced,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HardwareCommand {
    Probe,
    PreviewLighting {
        lighting: Lighting,
        mode: PreviewMode,
    },
    CancelPreview,
    ApplyLighting(Lighting),
    RetryApplyLighting(Lighting),
    ApplyProfile {
        profile: Profile,
        macros: MacroLibrary,
    },
    RetryApplyProfile {
        profile: Profile,
        macros: MacroLibrary,
    },
    FactoryReset,
    RetryFactoryReset,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HardwareEvent {
    ConnectionChanged(HardwareConnection),
    LivePreviewSent,
    ApplyStarted,
    ApplySucceeded,
    ApplyFailed {
        message: String,
        connection: HardwareConnection,
    },
    FactoryResetStarted,
    FactoryResetSucceeded,
    FactoryResetFailed {
        message: String,
        connection: HardwareConnection,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ApplyMode {
    Direct,
    ReprobeIfClosed,
}

enum WorkerInput {
    Command {
        cmd: HardwareCommand,
        enqueued_at: Duration,
    },
    Hotplug(HotplugEvent),
    ClockTick,
}

struct PendingPreview {
    lighting: Lighting,
    deadline: Duration,
}

/// Ensures background worker and hotplug threads exit cleanly when the last `HardwareHandle` drops.
struct ShutdownGuard {
    input_tx: std_mpsc::Sender<WorkerInput>,
    shutdown_flag: Arc<AtomicBool>,
}

impl Drop for ShutdownGuard {
    fn drop(&mut self) {
        self.shutdown_flag.store(true, Ordering::Release);
        let _ = self.input_tx.send(WorkerInput::Command {
            cmd: HardwareCommand::Shutdown,
            enqueued_at: Duration::ZERO,
        });
    }
}

/// Handle owned by the GUI (or headless tests) to communicate with `HardwareWorker`.
#[derive(Clone)]
pub struct HardwareHandle {
    guard: Arc<ShutdownGuard>,
    now_fn: Arc<dyn Fn() -> Duration + Send + Sync>,
    event_rx: Arc<Mutex<Option<tokio_mpsc::UnboundedReceiver<HardwareEvent>>>>,
}

impl HardwareHandle {
    pub fn send(&self, cmd: HardwareCommand) {
        if matches!(cmd, HardwareCommand::Shutdown) {
            self.guard.shutdown_flag.store(true, Ordering::Release);
        }
        let enqueued_at = (self.now_fn)();
        let _ = self
            .guard
            .input_tx
            .send(WorkerInput::Command { cmd, enqueued_at });
    }

    pub fn probe(&self) {
        self.send(HardwareCommand::Probe);
    }

    pub fn preview_lighting(&self, lighting: Lighting, mode: PreviewMode) {
        self.send(HardwareCommand::PreviewLighting { lighting, mode });
    }

    pub fn cancel_preview(&self) {
        self.send(HardwareCommand::CancelPreview);
    }

    pub fn apply_lighting(&self, lighting: Lighting) {
        self.send(HardwareCommand::ApplyLighting(lighting));
    }

    pub fn retry_apply_lighting(&self, lighting: Lighting) {
        self.send(HardwareCommand::RetryApplyLighting(lighting));
    }

    pub fn apply_profile(&self, profile: Profile, macros: MacroLibrary) {
        self.send(HardwareCommand::ApplyProfile { profile, macros });
    }

    pub fn retry_apply_profile(&self, profile: Profile, macros: MacroLibrary) {
        self.send(HardwareCommand::RetryApplyProfile { profile, macros });
    }

    pub fn factory_reset(&self) {
        self.send(HardwareCommand::FactoryReset);
    }

    pub fn retry_factory_reset(&self) {
        self.send(HardwareCommand::RetryFactoryReset);
    }

    pub fn shutdown(&self) {
        self.send(HardwareCommand::Shutdown);
    }

    /// Takes the event receiver once for an `iced::Subscription` stream.
    pub fn take_event_receiver(&self) -> Option<tokio_mpsc::UnboundedReceiver<HardwareEvent>> {
        self.event_rx.lock().ok()?.take()
    }

    /// Non-blocking poll for synchronous tests when no `iced::Subscription` took the receiver.
    pub fn try_recv_event(&self) -> Option<HardwareEvent> {
        let mut guard = self.event_rx.lock().ok()?;
        let rx = guard.as_mut()?;
        rx.try_recv().ok()
    }

    /// Waits up to `timeout` for the next `HardwareEvent` (primarily for headless tests).
    pub fn recv_event_timeout(&self, timeout: Duration) -> Option<HardwareEvent> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(ev) = self.try_recv_event() {
                return Some(ev);
            }
            if Instant::now() >= deadline {
                return None;
            }
            thread::sleep(Duration::from_millis(2));
        }
    }
}

pub struct HardwareWorker;

impl HardwareWorker {
    /// Spawns a dedicated OS thread exclusively owning `KeyboardSession<T, Arc<C>>` and
    /// listening to `HotplugWatcher` events.
    pub fn spawn<T: HidTransport, C: Clock, H: HotplugWatcher>(
        transport: T,
        clock: C,
        mut hotplug: H,
    ) -> HardwareHandle {
        let clock = Arc::new(clock);
        let (input_tx, input_rx) = std_mpsc::channel::<WorkerInput>();
        let (event_tx, event_rx) = tokio_mpsc::unbounded_channel();
        let shutdown_flag = Arc::new(AtomicBool::new(false));

        // Wake the worker immediately when a virtual test clock advances.
        let tick_tx = input_tx.clone();
        clock.set_waker(Arc::new(move || {
            let _ = tick_tx.send(WorkerInput::ClockTick);
        }));

        // Bridge HotplugWatcher into the worker's single input channel.
        let hotplug_tx = input_tx.clone();
        let hotplug_shutdown = Arc::clone(&shutdown_flag);
        thread::Builder::new()
            .name("openhailstorm-hotplug".to_string())
            .spawn(move || {
                while !hotplug_shutdown.load(Ordering::Acquire) {
                    match hotplug.next_event(HOTPLUG_POLL_SLICE) {
                        Ok(Some(ev)) => {
                            if hotplug_tx.send(WorkerInput::Hotplug(ev)).is_err() {
                                break;
                            }
                        }
                        Ok(None) => {}
                        Err(_) => break,
                    }
                }
            })
            .expect("spawn openhailstorm-hotplug thread");

        let worker_clock = Arc::clone(&clock);
        let worker_shutdown = Arc::clone(&shutdown_flag);
        thread::Builder::new()
            .name("openhailstorm-hid-worker".to_string())
            .spawn(move || {
                let mut state = WorkerState {
                    session: KeyboardSession::new(transport, Arc::clone(&worker_clock)),
                    current_connection: HardwareConnection::Disconnected,
                    pending_preview: None,
                    event_tx,
                };

                let mut running = true;
                while running {
                    let first_msg = if let Some(pending) = &state.pending_preview {
                        let remaining = pending.deadline.saturating_sub(worker_clock.now());
                        if remaining.is_zero() {
                            None
                        } else if let Some(wait) = worker_clock.real_wait_for(remaining) {
                            match input_rx.recv_timeout(wait) {
                                Ok(msg) => Some(msg),
                                Err(std_mpsc::RecvTimeoutError::Timeout) => None,
                                Err(std_mpsc::RecvTimeoutError::Disconnected) => break,
                            }
                        } else {
                            match input_rx.recv() {
                                Ok(msg) => Some(msg),
                                Err(_) => break,
                            }
                        }
                    } else {
                        match input_rx.recv() {
                            Ok(msg) => Some(msg),
                            Err(_) => break,
                        }
                    };

                    if let Some(msg) = first_msg {
                        running = state.handle_input(msg);
                    }

                    // Drain any already-queued inputs so Apply / Cancel / Disconnect always
                    // preempt an expiring debounced preview.
                    while running {
                        match input_rx.try_recv() {
                            Ok(msg) => {
                                running = state.handle_input(msg);
                            }
                            Err(std_mpsc::TryRecvError::Empty) => break,
                            Err(std_mpsc::TryRecvError::Disconnected) => {
                                running = false;
                                break;
                            }
                        }
                    }

                    if !running {
                        break;
                    }

                    if let Some(pending) = &state.pending_preview
                        && worker_clock.now() >= pending.deadline
                    {
                        let lighting = state.pending_preview.take().unwrap().lighting;
                        state.send_preview_lighting(&lighting);
                    }
                }

                worker_shutdown.store(true, Ordering::Release);
                state.session.disconnect();
            })
            .expect("spawn openhailstorm-hid-worker thread");

        let now_clock = Arc::clone(&clock);
        HardwareHandle {
            guard: Arc::new(ShutdownGuard {
                input_tx,
                shutdown_flag,
            }),
            now_fn: Arc::new(move || now_clock.now()),
            event_rx: Arc::new(Mutex::new(Some(event_rx))),
        }
    }
}

struct WorkerState<T: HidTransport, C: Clock> {
    session: KeyboardSession<T, C>,
    current_connection: HardwareConnection,
    pending_preview: Option<PendingPreview>,
    event_tx: tokio_mpsc::UnboundedSender<HardwareEvent>,
}

impl<T: HidTransport, C: Clock> WorkerState<T, C> {
    fn handle_input(&mut self, input: WorkerInput) -> bool {
        match input {
            WorkerInput::ClockTick => true,
            WorkerInput::Command { cmd, enqueued_at } => match cmd {
                HardwareCommand::Probe => {
                    self.pending_preview = None;
                    let conn = self.probe_connection();
                    self.current_connection = conn.clone();
                    let _ = self.event_tx.send(HardwareEvent::ConnectionChanged(conn));
                    true
                }
                HardwareCommand::PreviewLighting { lighting, mode } => {
                    if !self.session.is_open() {
                        self.pending_preview = None;
                        return true;
                    }
                    match mode {
                        PreviewMode::Immediate => {
                            self.pending_preview = None;
                            self.send_preview_lighting(&lighting);
                        }
                        PreviewMode::Debounced => {
                            self.pending_preview = Some(PendingPreview {
                                lighting,
                                deadline: enqueued_at + LIVE_PREVIEW_DEBOUNCE,
                            });
                        }
                    }
                    true
                }
                HardwareCommand::CancelPreview => {
                    self.pending_preview = None;
                    true
                }
                HardwareCommand::ApplyLighting(lighting) => {
                    self.pending_preview = None;
                    self.run_apply(ApplyMode::Direct, |session| {
                        session.apply_lighting(&lighting)
                    });
                    true
                }
                HardwareCommand::RetryApplyLighting(lighting) => {
                    self.pending_preview = None;
                    self.run_apply(ApplyMode::ReprobeIfClosed, |session| {
                        session.apply_lighting(&lighting)
                    });
                    true
                }
                HardwareCommand::ApplyProfile { profile, macros } => {
                    self.pending_preview = None;
                    self.run_apply(ApplyMode::Direct, |session| {
                        session.apply_profile(&profile, &macros)
                    });
                    true
                }
                HardwareCommand::RetryApplyProfile { profile, macros } => {
                    self.pending_preview = None;
                    self.run_apply(ApplyMode::ReprobeIfClosed, |session| {
                        session.apply_profile(&profile, &macros)
                    });
                    true
                }
                HardwareCommand::FactoryReset => {
                    self.pending_preview = None;
                    self.run_factory_reset(ApplyMode::Direct);
                    true
                }
                HardwareCommand::RetryFactoryReset => {
                    self.pending_preview = None;
                    self.run_factory_reset(ApplyMode::ReprobeIfClosed);
                    true
                }
                HardwareCommand::Shutdown => {
                    self.pending_preview = None;
                    self.session.disconnect();
                    false
                }
            },
            WorkerInput::Hotplug(event) => {
                self.handle_hotplug(event);
                true
            }
        }
    }

    fn handle_hotplug(&mut self, event: HotplugEvent) {
        match event {
            HotplugEvent::Removed { devnode } => {
                let matches_active = match &self.current_connection {
                    HardwareConnection::Connected(info) => {
                        devnode.is_none() || devnode.as_deref() == Some(info.path.as_str())
                    }
                    HardwareConnection::PermissionDenied(diag) => {
                        devnode.is_none() || devnode.as_deref() == Some(diag.device_path.as_str())
                    }
                    HardwareConnection::Disconnected => false,
                };

                if matches_active {
                    self.pending_preview = None;
                    self.session.disconnect();
                    self.current_connection = HardwareConnection::Disconnected;
                    let _ = self.event_tx.send(HardwareEvent::ConnectionChanged(
                        HardwareConnection::Disconnected,
                    ));
                }
            }
            HotplugEvent::Added { .. } => {
                if matches!(self.current_connection, HardwareConnection::Connected(_))
                    && self.session.is_open()
                {
                    return;
                }
                let conn = self.probe_connection();
                if conn != self.current_connection {
                    self.current_connection = conn.clone();
                    let _ = self.event_tx.send(HardwareEvent::ConnectionChanged(conn));
                }
            }
        }
    }

    fn probe_connection(&mut self) -> HardwareConnection {
        match self.session.probe() {
            Ok(info) => HardwareConnection::Connected(info),
            Err(err) => connection_for_error(&err),
        }
    }

    fn send_preview_lighting(&mut self, lighting: &Lighting) {
        match self.session.preview_lighting(lighting) {
            Ok(()) => {
                let _ = self.event_tx.send(HardwareEvent::LivePreviewSent);
            }
            Err(err) => {
                let conn = connection_for_error(&err);
                self.current_connection = conn.clone();
                let _ = self.event_tx.send(HardwareEvent::ConnectionChanged(conn));
            }
        }
    }

    fn ensure_open_for_write(&mut self, mode: ApplyMode) -> Result<(), HidError> {
        if mode == ApplyMode::ReprobeIfClosed && !self.session.is_open() {
            let info = self.session.probe()?;
            let conn = HardwareConnection::Connected(info);
            self.current_connection = conn.clone();
            let _ = self.event_tx.send(HardwareEvent::ConnectionChanged(conn));
        }
        Ok(())
    }

    fn run_apply<F>(&mut self, mode: ApplyMode, op: F)
    where
        F: FnOnce(&mut KeyboardSession<T, C>) -> Result<(), HidError>,
    {
        let _ = self.event_tx.send(HardwareEvent::ApplyStarted);

        let result = self
            .ensure_open_for_write(mode)
            .and_then(|()| op(&mut self.session));

        match result {
            Ok(()) => {
                let _ = self.event_tx.send(HardwareEvent::ApplySucceeded);
            }
            Err(err) => {
                let conn = connection_for_error(&err);
                self.current_connection = conn.clone();
                let _ = self.event_tx.send(HardwareEvent::ApplyFailed {
                    message: err.to_string(),
                    connection: conn,
                });
            }
        }
    }

    fn run_factory_reset(&mut self, mode: ApplyMode) {
        let _ = self.event_tx.send(HardwareEvent::FactoryResetStarted);

        let result = self
            .ensure_open_for_write(mode)
            .and_then(|()| self.session.factory_reset());

        match result {
            Ok(()) => {
                let _ = self.event_tx.send(HardwareEvent::FactoryResetSucceeded);
            }
            Err(err) => {
                let conn = connection_for_error(&err);
                self.current_connection = conn.clone();
                let _ = self.event_tx.send(HardwareEvent::FactoryResetFailed {
                    message: err.to_string(),
                    connection: conn,
                });
            }
        }
    }
}

fn connection_for_error(err: &HidError) -> HardwareConnection {
    match err {
        HidError::PermissionDenied(diag) => HardwareConnection::PermissionDenied(diag.clone()),
        _ => HardwareConnection::Disconnected,
    }
}
