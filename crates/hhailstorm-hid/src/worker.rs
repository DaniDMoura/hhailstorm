//! Dedicated single-owner `std::thread` `HardwareWorker` paired with `tokio` event channels,
//! `HotplugWatcher` integration, and deterministic `~90 ms` debounced Live Preview.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc as std_mpsc};
use std::thread;
use std::time::{Duration, Instant};

use hhailstorm_core::domain::Lighting;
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

#[derive(Debug, Clone)]
pub enum HardwareCommand {
    Probe,
    PreviewLighting {
        lighting: Lighting,
        mode: PreviewMode,
    },
    CancelPreview,
    ApplyLighting(Lighting),
    RetryApplyLighting(Lighting),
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

/// Handle owned by the GUI (or headless tests) to communicate with `HardwareWorker`.
#[derive(Clone)]
pub struct HardwareHandle {
    input_tx: std_mpsc::Sender<WorkerInput>,
    now_fn: Arc<dyn Fn() -> Duration + Send + Sync>,
    event_rx: Arc<Mutex<Option<tokio_mpsc::UnboundedReceiver<HardwareEvent>>>>,
}

impl HardwareHandle {
    pub fn send(&self, cmd: HardwareCommand) {
        let enqueued_at = (self.now_fn)();
        let _ = self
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
            .name("hhailstorm-hotplug".to_string())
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
            .expect("spawn hhailstorm-hotplug thread");

        let worker_clock = Arc::clone(&clock);
        let worker_shutdown = Arc::clone(&shutdown_flag);
        thread::Builder::new()
            .name("hhailstorm-hid-worker".to_string())
            .spawn(move || {
                let mut session = KeyboardSession::new(transport, Arc::clone(&worker_clock));
                let mut current_connection = HardwareConnection::Disconnected;
                let mut pending_preview: Option<PendingPreview> = None;

                let mut running = true;
                while running {
                    let first_msg = if let Some(pending) = &pending_preview {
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
                        running = handle_input(
                            msg,
                            &mut session,
                            &mut current_connection,
                            &mut pending_preview,
                            &event_tx,
                        );
                    }

                    // Drain any already-queued inputs so Apply / Cancel / Disconnect always
                    // preempt an expiring debounced preview.
                    while running {
                        match input_rx.try_recv() {
                            Ok(msg) => {
                                running = handle_input(
                                    msg,
                                    &mut session,
                                    &mut current_connection,
                                    &mut pending_preview,
                                    &event_tx,
                                );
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

                    if let Some(pending) = &pending_preview
                        && worker_clock.now() >= pending.deadline
                    {
                        let lighting = pending_preview.take().unwrap().lighting;
                        send_preview_lighting(
                            &mut session,
                            &lighting,
                            &mut current_connection,
                            &event_tx,
                        );
                    }
                }

                worker_shutdown.store(true, Ordering::Release);
                session.disconnect();
            })
            .expect("spawn hhailstorm-hid-worker thread");

        let now_clock = Arc::clone(&clock);
        HardwareHandle {
            input_tx,
            now_fn: Arc::new(move || now_clock.now()),
            event_rx: Arc::new(Mutex::new(Some(event_rx))),
        }
    }
}

fn handle_input<T: HidTransport, C: Clock>(
    input: WorkerInput,
    session: &mut KeyboardSession<T, C>,
    current_connection: &mut HardwareConnection,
    pending_preview: &mut Option<PendingPreview>,
    event_tx: &tokio_mpsc::UnboundedSender<HardwareEvent>,
) -> bool {
    match input {
        WorkerInput::ClockTick => true,
        WorkerInput::Command { cmd, enqueued_at } => match cmd {
            HardwareCommand::Probe => {
                *pending_preview = None;
                let conn = probe_connection(session);
                *current_connection = conn.clone();
                let _ = event_tx.send(HardwareEvent::ConnectionChanged(conn));
                true
            }
            HardwareCommand::PreviewLighting { lighting, mode } => {
                if !session.is_open() {
                    *pending_preview = None;
                    return true;
                }
                match mode {
                    PreviewMode::Immediate => {
                        *pending_preview = None;
                        send_preview_lighting(session, &lighting, current_connection, event_tx);
                    }
                    PreviewMode::Debounced => {
                        *pending_preview = Some(PendingPreview {
                            lighting,
                            deadline: enqueued_at + LIVE_PREVIEW_DEBOUNCE,
                        });
                    }
                }
                true
            }
            HardwareCommand::CancelPreview => {
                *pending_preview = None;
                true
            }
            HardwareCommand::ApplyLighting(lighting) => {
                *pending_preview = None;
                run_apply(session, &lighting, false, current_connection, event_tx);
                true
            }
            HardwareCommand::RetryApplyLighting(lighting) => {
                *pending_preview = None;
                run_apply(session, &lighting, true, current_connection, event_tx);
                true
            }
            HardwareCommand::Shutdown => {
                *pending_preview = None;
                session.disconnect();
                false
            }
        },
        WorkerInput::Hotplug(event) => {
            handle_hotplug(
                event,
                session,
                current_connection,
                pending_preview,
                event_tx,
            );
            true
        }
    }
}

fn handle_hotplug<T: HidTransport, C: Clock>(
    event: HotplugEvent,
    session: &mut KeyboardSession<T, C>,
    current_connection: &mut HardwareConnection,
    pending_preview: &mut Option<PendingPreview>,
    event_tx: &tokio_mpsc::UnboundedSender<HardwareEvent>,
) {
    match event {
        HotplugEvent::Removed { devnode } => {
            let matches_active = match current_connection {
                HardwareConnection::Connected(info) => {
                    devnode.is_none() || devnode.as_deref() == Some(info.path.as_str())
                }
                HardwareConnection::PermissionDenied(diag) => {
                    devnode.is_none() || devnode.as_deref() == Some(diag.device_path.as_str())
                }
                HardwareConnection::Disconnected => false,
            };

            if matches_active {
                *pending_preview = None;
                session.disconnect();
                *current_connection = HardwareConnection::Disconnected;
                let _ = event_tx.send(HardwareEvent::ConnectionChanged(
                    HardwareConnection::Disconnected,
                ));
            }
        }
        HotplugEvent::Added { .. } => {
            if matches!(current_connection, HardwareConnection::Connected(_)) && session.is_open() {
                return;
            }
            let conn = probe_connection(session);
            if conn != *current_connection {
                *current_connection = conn.clone();
                let _ = event_tx.send(HardwareEvent::ConnectionChanged(conn));
            }
        }
    }
}

fn probe_connection<T: HidTransport, C: Clock>(
    session: &mut KeyboardSession<T, C>,
) -> HardwareConnection {
    match session.probe() {
        Ok(info) => HardwareConnection::Connected(info),
        Err(HidError::PermissionDenied(diag)) => HardwareConnection::PermissionDenied(diag),
        Err(_) => HardwareConnection::Disconnected,
    }
}

fn send_preview_lighting<T: HidTransport, C: Clock>(
    session: &mut KeyboardSession<T, C>,
    lighting: &Lighting,
    current_connection: &mut HardwareConnection,
    event_tx: &tokio_mpsc::UnboundedSender<HardwareEvent>,
) {
    match session.preview_lighting(lighting) {
        Ok(()) => {
            let _ = event_tx.send(HardwareEvent::LivePreviewSent);
        }
        Err(err) => {
            let conn = connection_for_error(&err);
            *current_connection = conn.clone();
            let _ = event_tx.send(HardwareEvent::ConnectionChanged(conn));
        }
    }
}

fn run_apply<T: HidTransport, C: Clock>(
    session: &mut KeyboardSession<T, C>,
    lighting: &Lighting,
    reprobe_if_closed: bool,
    current_connection: &mut HardwareConnection,
    event_tx: &tokio_mpsc::UnboundedSender<HardwareEvent>,
) {
    let _ = event_tx.send(HardwareEvent::ApplyStarted);

    if reprobe_if_closed && !session.is_open() {
        match session.probe() {
            Ok(info) => {
                let conn = HardwareConnection::Connected(info);
                *current_connection = conn.clone();
                let _ = event_tx.send(HardwareEvent::ConnectionChanged(conn));
            }
            Err(err) => {
                let conn = connection_for_error(&err);
                *current_connection = conn.clone();
                let _ = event_tx.send(HardwareEvent::ApplyFailed {
                    message: err.to_string(),
                    connection: conn,
                });
                return;
            }
        }
    }

    match session.apply_lighting(lighting) {
        Ok(()) => {
            let _ = event_tx.send(HardwareEvent::ApplySucceeded);
        }
        Err(err) => {
            let conn = connection_for_error(&err);
            *current_connection = conn.clone();
            let _ = event_tx.send(HardwareEvent::ApplyFailed {
                message: err.to_string(),
                connection: conn,
            });
        }
    }
}

fn connection_for_error(err: &HidError) -> HardwareConnection {
    match err {
        HidError::PermissionDenied(diag) => HardwareConnection::PermissionDenied(diag.clone()),
        _ => HardwareConnection::Disconnected,
    }
}
