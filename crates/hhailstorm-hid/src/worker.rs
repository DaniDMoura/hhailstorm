//! Dedicated single-owner `std::thread` `HardwareWorker` paired with `tokio` channels.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use hhailstorm_core::domain::Lighting;
use tokio::sync::mpsc;

use crate::session::KeyboardSession;
use crate::transport::{Clock, HardwareConnection, HidError, HidTransport};

#[derive(Debug, Clone)]
pub enum HardwareCommand {
    Probe,
    ApplyLighting(Lighting),
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HardwareEvent {
    ConnectionChanged(HardwareConnection),
    ApplyStarted,
    ApplySucceeded,
    ApplyFailed {
        message: String,
        connection: HardwareConnection,
    },
}

/// Handle owned by the GUI (or headless tests) to communicate with `HardwareWorker`.
#[derive(Clone)]
pub struct HardwareHandle {
    cmd_tx: mpsc::UnboundedSender<HardwareCommand>,
    event_rx: Arc<Mutex<Option<mpsc::UnboundedReceiver<HardwareEvent>>>>,
}

impl HardwareHandle {
    pub fn send(&self, cmd: HardwareCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn probe(&self) {
        self.send(HardwareCommand::Probe);
    }

    pub fn apply_lighting(&self, lighting: Lighting) {
        self.send(HardwareCommand::ApplyLighting(lighting));
    }

    pub fn shutdown(&self) {
        self.send(HardwareCommand::Shutdown);
    }

    /// Takes the event receiver once for an `iced::Subscription` stream.
    pub fn take_event_receiver(&self) -> Option<mpsc::UnboundedReceiver<HardwareEvent>> {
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
    /// Spawns a dedicated OS thread exclusively owning `KeyboardSession<T, C>`.
    pub fn spawn<T: HidTransport, C: Clock>(transport: T, clock: C) -> HardwareHandle {
        let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel();
        let (event_tx, event_rx) = mpsc::unbounded_channel();

        thread::Builder::new()
            .name("hhailstorm-hid-worker".to_string())
            .spawn(move || {
                let mut session = KeyboardSession::new(transport, clock);
                while let Some(cmd) = cmd_rx.blocking_recv() {
                    match cmd {
                        HardwareCommand::Probe => {
                            let connection = match session.probe() {
                                Ok(info) => HardwareConnection::Connected(info),
                                Err(HidError::PermissionDenied(diag)) => {
                                    HardwareConnection::PermissionDenied(diag)
                                }
                                Err(_) => HardwareConnection::Disconnected,
                            };
                            let _ = event_tx.send(HardwareEvent::ConnectionChanged(connection));
                        }
                        HardwareCommand::ApplyLighting(lighting) => {
                            let _ = event_tx.send(HardwareEvent::ApplyStarted);
                            match session.apply_lighting(&lighting) {
                                Ok(()) => {
                                    let _ = event_tx.send(HardwareEvent::ApplySucceeded);
                                }
                                Err(err) => {
                                    let connection = match &err {
                                        HidError::PermissionDenied(diag) => {
                                            HardwareConnection::PermissionDenied(diag.clone())
                                        }
                                        _ => HardwareConnection::Disconnected,
                                    };
                                    let _ = event_tx.send(HardwareEvent::ApplyFailed {
                                        message: err.to_string(),
                                        connection,
                                    });
                                }
                            }
                        }
                        HardwareCommand::Shutdown => {
                            session.disconnect();
                            break;
                        }
                    }
                }
            })
            .expect("spawn hhailstorm-hid-worker thread");

        HardwareHandle {
            cmd_tx,
            event_rx: Arc::new(Mutex::new(Some(event_rx))),
        }
    }
}
