//! Test-only `MockHidTransport` and `NoopClock` (never compiled into release builds).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hhailstorm_core::protocol::{Opcode, REPORT_LEN, VerifiedReport};

use crate::transport::{Clock, HidError, HidTransport, UdevDiagnostic, validate_read_timeout};

#[derive(Debug, Clone)]
enum OpenOutcome {
    Connected(String),
    Disconnected,
    PermissionDenied(String),
}

#[derive(Debug)]
struct MockState {
    open_outcome: OpenOutcome,
    is_open: bool,
    open_count: usize,
    close_count: usize,
    drain_count: usize,
    stale_inputs: VecDeque<[u8; REPORT_LEN]>,
    pending_reads: VecDeque<Result<Option<[u8; REPORT_LEN]>, String>>,
    recorded_reports: Vec<[u8; REPORT_LEN]>,
    next_write_error: Option<String>,
    auto_reply_hailstorm: bool,
}

/// Shareable read/control handle for inspecting recorded 64-byte packets and injecting faults.
#[derive(Debug, Clone)]
pub struct MockObserver {
    state: Arc<Mutex<MockState>>,
}

impl MockObserver {
    pub fn recorded_reports(&self) -> Vec<[u8; REPORT_LEN]> {
        self.state.lock().unwrap().recorded_reports.clone()
    }

    pub fn is_open(&self) -> bool {
        self.state.lock().unwrap().is_open
    }

    pub fn close_count(&self) -> usize {
        self.state.lock().unwrap().close_count
    }

    pub fn drain_count(&self) -> usize {
        self.state.lock().unwrap().drain_count
    }

    pub fn push_stale_input(&self, report: [u8; REPORT_LEN]) {
        self.state.lock().unwrap().stale_inputs.push_back(report);
    }

    pub fn fail_next_write(&self, message: impl Into<String>) {
        self.state.lock().unwrap().next_write_error = Some(message.into());
    }
}

#[derive(Debug)]
pub struct MockHidTransport {
    state: Arc<Mutex<MockState>>,
}

impl MockHidTransport {
    /// Creates a mock connected Husky Hailstorm 65% ABNT2 (`MK69_JLRGB,1.04`) that responds
    /// authentically to `0x0D` and `0x0A` queries.
    pub fn connected_hailstorm(path: impl Into<String>) -> Self {
        Self {
            state: Arc::new(Mutex::new(MockState {
                open_outcome: OpenOutcome::Connected(path.into()),
                is_open: false,
                open_count: 0,
                close_count: 0,
                drain_count: 0,
                stale_inputs: VecDeque::new(),
                pending_reads: VecDeque::new(),
                recorded_reports: Vec::new(),
                next_write_error: None,
                auto_reply_hailstorm: true,
            })),
        }
    }

    pub fn disconnected() -> Self {
        Self {
            state: Arc::new(Mutex::new(MockState {
                open_outcome: OpenOutcome::Disconnected,
                is_open: false,
                open_count: 0,
                close_count: 0,
                drain_count: 0,
                stale_inputs: VecDeque::new(),
                pending_reads: VecDeque::new(),
                recorded_reports: Vec::new(),
                next_write_error: None,
                auto_reply_hailstorm: false,
            })),
        }
    }

    pub fn permission_denied(path: impl Into<String>) -> Self {
        Self {
            state: Arc::new(Mutex::new(MockState {
                open_outcome: OpenOutcome::PermissionDenied(path.into()),
                is_open: false,
                open_count: 0,
                close_count: 0,
                drain_count: 0,
                stale_inputs: VecDeque::new(),
                pending_reads: VecDeque::new(),
                recorded_reports: Vec::new(),
                next_write_error: None,
                auto_reply_hailstorm: false,
            })),
        }
    }

    pub fn observer(&self) -> MockObserver {
        MockObserver {
            state: Arc::clone(&self.state),
        }
    }
}

impl HidTransport for MockHidTransport {
    fn detect_and_open(&mut self) -> Result<String, HidError> {
        let mut st = self.state.lock().unwrap();
        match st.open_outcome.clone() {
            OpenOutcome::Connected(path) => {
                st.is_open = true;
                st.open_count += 1;
                Ok(path)
            }
            OpenOutcome::Disconnected => {
                st.is_open = false;
                Err(HidError::Disconnected)
            }
            OpenOutcome::PermissionDenied(path) => {
                st.is_open = false;
                Err(HidError::PermissionDenied(UdevDiagnostic::new(path)))
            }
        }
    }

    fn is_open(&self) -> bool {
        self.state.lock().unwrap().is_open
    }

    fn write_report(&mut self, report: &VerifiedReport) -> Result<(), HidError> {
        let mut st = self.state.lock().unwrap();
        if !st.is_open {
            return Err(HidError::Disconnected);
        }
        if let Some(msg) = st.next_write_error.take() {
            return Err(HidError::Io(msg));
        }
        let bytes = *report.as_bytes();
        st.recorded_reports.push(bytes);

        if st.auto_reply_hailstorm {
            match report.opcode() {
                Opcode::FirmwareQuery => {
                    let mut reply = [0u8; REPORT_LEN];
                    reply[0] = 0x01;
                    reply[1] = 0x0D;
                    let csv = b"WM32W5152,01,KB,EZ,MK69_JLRGB,1.04";
                    reply[6..6 + csv.len()].copy_from_slice(csv);
                    st.pending_reads.push_back(Ok(Some(reply)));
                }
                Opcode::EffectsQuery => {
                    let mut reply = [0u8; REPORT_LEN];
                    reply[0] = 0x01;
                    reply[1] = 0x0A;
                    let payload = [
                        2, 1, 3, 9, 4, 0, 14, 15, 6, 7, 11, 12, 16, 8, 0xA5, 0x5A, 4, 4,
                    ];
                    reply[6..6 + payload.len()].copy_from_slice(&payload);
                    st.pending_reads.push_back(Ok(Some(reply)));
                }
                _ => {}
            }
        }

        Ok(())
    }

    fn read_report(&mut self, timeout: Duration) -> Result<Option<[u8; REPORT_LEN]>, HidError> {
        validate_read_timeout(timeout)?;
        let mut st = self.state.lock().unwrap();
        if !st.is_open {
            return Err(HidError::Disconnected);
        }
        if let Some(stale) = st.stale_inputs.pop_front() {
            return Ok(Some(stale));
        }
        match st.pending_reads.pop_front() {
            Some(Ok(report)) => Ok(report),
            Some(Err(msg)) => Err(HidError::Io(msg)),
            None => Ok(None),
        }
    }

    fn drain_input(&mut self) -> Result<usize, HidError> {
        let mut st = self.state.lock().unwrap();
        if !st.is_open {
            return Err(HidError::Disconnected);
        }
        let count = st.stale_inputs.len();
        st.stale_inputs.clear();
        st.drain_count += 1;
        Ok(count)
    }

    fn close(&mut self) {
        let mut st = self.state.lock().unwrap();
        if st.is_open {
            st.is_open = false;
            st.close_count += 1;
        }
    }
}

/// Deterministic zero-sleep test clock.
#[derive(Debug, Clone)]
pub struct NoopClock {
    epoch_ms: u16,
    sleeps: Arc<Mutex<Vec<Duration>>>,
}

impl NoopClock {
    pub fn new(epoch_ms: u16) -> Self {
        Self {
            epoch_ms,
            sleeps: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn recorded_sleeps(&self) -> Vec<Duration> {
        self.sleeps.lock().unwrap().clone()
    }
}

impl Clock for NoopClock {
    fn sleep(&self, duration: Duration) {
        self.sleeps.lock().unwrap().push(duration);
    }

    fn epoch_ms_low16(&self) -> u16 {
        self.epoch_ms
    }
}
