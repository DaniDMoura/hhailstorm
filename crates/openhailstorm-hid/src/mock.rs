//! Test-only `MockHidTransport`, `NoopClock`, and `MockHotplug`
//! (never compiled into release builds).

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use openhailstorm_core::protocol::{Opcode, REPORT_LEN, VerifiedReport};

use crate::hotplug::{HotplugClosed, HotplugEvent, HotplugWatcher};
use crate::transport::{Clock, HidError, HidTransport, UdevDiagnostic, validate_read_timeout};

const DEFAULT_FIRMWARE_CSV: &str = "WM32W5152,01,KB,EZ,MK69_JLRGB,1.04";

#[derive(Debug, Clone)]
enum OpenOutcome {
    Connected(String),
    Disconnected,
    PermissionDenied(String),
}

/// Fault-injection schedule for `0x19` Macro ACK replies in tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroAckBehavior {
    /// Reply with authentic 64-byte Hailstorm ACK `[0x01, 0x19, 0x00, 0x00, ...]`.
    Ack,
    /// Do not reply (simulates 100 ms read timeout).
    Timeout,
    /// Reply with a report carrying a non-`0x19` opcode byte (must be discarded).
    WrongOpcode(u8),
}

#[derive(Debug)]
struct MockState {
    open_outcome: OpenOutcome,
    is_open: bool,
    open_count: usize,
    close_count: usize,
    drain_count: usize,
    total_drained_reports: usize,
    stale_inputs: VecDeque<[u8; REPORT_LEN]>,
    pending_reads: VecDeque<Result<Option<[u8; REPORT_LEN]>, String>>,
    macro_ack_queue: VecDeque<MacroAckBehavior>,
    recorded_reports: Vec<[u8; REPORT_LEN]>,
    next_write_error: Option<String>,
    fail_write_countdown: Option<(usize, String)>,
    auto_reply_hailstorm: bool,
    firmware_csv: String,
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

    pub fn total_drained_reports(&self) -> usize {
        self.state.lock().unwrap().total_drained_reports
    }

    pub fn pending_stale_inputs_len(&self) -> usize {
        self.state.lock().unwrap().stale_inputs.len()
    }

    pub fn push_stale_input(&self, report: [u8; REPORT_LEN]) {
        self.state.lock().unwrap().stale_inputs.push_back(report);
    }

    /// Schedules the reply behavior for the next `0x19` Macro packet write (FIFO).
    /// When empty, `MockHidTransport` defaults to `MacroAckBehavior::Ack`.
    pub fn push_macro_ack_behavior(&self, behavior: MacroAckBehavior) {
        self.state
            .lock()
            .unwrap()
            .macro_ack_queue
            .push_back(behavior);
    }

    pub fn fail_next_write(&self, message: impl Into<String>) {
        self.state.lock().unwrap().next_write_error = Some(message.into());
    }

    /// Fails the `n`-th subsequent write (`1` = next write, `5` = 5th write from now).
    pub fn fail_write_after(&self, nth_write: usize, message: impl Into<String>) {
        self.state.lock().unwrap().fail_write_countdown = Some((nth_write.max(1), message.into()));
    }

    pub fn set_connected(&self, path: impl Into<String>) {
        let mut st = self.state.lock().unwrap();
        st.open_outcome = OpenOutcome::Connected(path.into());
        st.auto_reply_hailstorm = true;
    }

    pub fn set_disconnected(&self) {
        let mut st = self.state.lock().unwrap();
        st.open_outcome = OpenOutcome::Disconnected;
    }

    pub fn set_permission_denied(&self, path: impl Into<String>) {
        let mut st = self.state.lock().unwrap();
        st.open_outcome = OpenOutcome::PermissionDenied(path.into());
    }

    pub fn set_firmware_csv(&self, csv: impl Into<String>) {
        self.state.lock().unwrap().firmware_csv = csv.into();
    }
}

#[derive(Debug)]
pub struct MockHidTransport {
    state: Arc<Mutex<MockState>>,
}

impl MockHidTransport {
    fn with_outcome(open_outcome: OpenOutcome, auto_reply_hailstorm: bool) -> Self {
        Self {
            state: Arc::new(Mutex::new(MockState {
                open_outcome,
                is_open: false,
                open_count: 0,
                close_count: 0,
                drain_count: 0,
                total_drained_reports: 0,
                stale_inputs: VecDeque::new(),
                pending_reads: VecDeque::new(),
                macro_ack_queue: VecDeque::new(),
                recorded_reports: Vec::new(),
                next_write_error: None,
                fail_write_countdown: None,
                auto_reply_hailstorm,
                firmware_csv: DEFAULT_FIRMWARE_CSV.to_string(),
            })),
        }
    }

    /// Creates a mock connected Husky Hailstorm 65% ABNT2 (`MK69_JLRGB,1.04`) that responds
    /// authentically to `0x0D` and `0x0A` queries.
    pub fn connected_hailstorm(path: impl Into<String>) -> Self {
        Self::with_outcome(OpenOutcome::Connected(path.into()), true)
    }

    pub fn disconnected() -> Self {
        Self::with_outcome(OpenOutcome::Disconnected, false)
    }

    pub fn permission_denied(path: impl Into<String>) -> Self {
        Self::with_outcome(OpenOutcome::PermissionDenied(path.into()), false)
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
        if let Some((remaining, msg)) = st.fail_write_countdown.take() {
            if remaining <= 1 {
                return Err(HidError::Io(msg));
            }
            st.fail_write_countdown = Some((remaining - 1, msg));
        }
        let bytes = *report.as_bytes();
        st.recorded_reports.push(bytes);

        if st.auto_reply_hailstorm {
            match report.opcode() {
                Opcode::FirmwareQuery => {
                    let mut reply = [0u8; REPORT_LEN];
                    reply[0] = 0x01;
                    reply[1] = 0x0D;
                    let csv = st.firmware_csv.as_bytes();
                    let copy_len = csv.len().min(REPORT_LEN - 6);
                    reply[6..6 + copy_len].copy_from_slice(&csv[..copy_len]);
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
                Opcode::LayerBindings => {
                    // Physical firmware queues one unread 0x18 input report per 0x18 write
                    // (20 queued reports across Base + FN layers; wire-protocol-verified.md §2.4).
                    let mut queued = [0u8; REPORT_LEN];
                    queued[0] = 0x01;
                    queued[1] = 0x18;
                    queued[2] = bytes[2];
                    queued[4] = bytes[4];
                    st.stale_inputs.push_back(queued);
                }
                Opcode::Macro => {
                    let behavior = st
                        .macro_ack_queue
                        .pop_front()
                        .unwrap_or(MacroAckBehavior::Ack);
                    match behavior {
                        MacroAckBehavior::Ack => {
                            // Live-verified Hailstorm 0x19 ACK: [0x01, 0x19, 0x00, 0x00, ...]
                            // (r[2] and r[4] are always 0x00, never echoing slot/N).
                            let mut ack = [0u8; REPORT_LEN];
                            ack[0] = 0x01;
                            ack[1] = 0x19;
                            st.pending_reads.push_back(Ok(Some(ack)));
                        }
                        MacroAckBehavior::Timeout => {}
                        MacroAckBehavior::WrongOpcode(op) => {
                            let mut wrong = [0u8; REPORT_LEN];
                            wrong[0] = 0x01;
                            wrong[1] = op;
                            st.pending_reads.push_back(Ok(Some(wrong)));
                        }
                    }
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
        st.total_drained_reports += count;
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

struct NoopClockState {
    now: Duration,
    sleeps: Vec<Duration>,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// Deterministic zero-sleep virtual test clock.
#[derive(Clone)]
pub struct NoopClock {
    epoch_ms: u16,
    state: Arc<Mutex<NoopClockState>>,
}

impl fmt::Debug for NoopClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let st = self.state.lock().unwrap();
        f.debug_struct("NoopClock")
            .field("epoch_ms", &self.epoch_ms)
            .field("now", &st.now)
            .field("sleeps", &st.sleeps)
            .finish()
    }
}

impl NoopClock {
    pub fn new(epoch_ms: u16) -> Self {
        Self {
            epoch_ms,
            state: Arc::new(Mutex::new(NoopClockState {
                now: Duration::ZERO,
                sleeps: Vec::new(),
                waker: None,
            })),
        }
    }

    pub fn recorded_sleeps(&self) -> Vec<Duration> {
        self.state.lock().unwrap().sleeps.clone()
    }

    /// Advances virtual monotonic time and wakes any waiting `HardwareWorker`.
    pub fn advance(&self, delta: Duration) {
        let waker = {
            let mut st = self.state.lock().unwrap();
            st.now += delta;
            st.waker.clone()
        };
        if let Some(wake) = waker {
            wake();
        }
    }
}

impl Clock for NoopClock {
    fn sleep(&self, duration: Duration) {
        self.state.lock().unwrap().sleeps.push(duration);
    }

    fn epoch_ms_low16(&self) -> u16 {
        self.epoch_ms
    }

    fn now(&self) -> Duration {
        self.state.lock().unwrap().now
    }

    fn real_wait_for(&self, _remaining: Duration) -> Option<Duration> {
        None
    }

    fn set_waker(&self, waker: Arc<dyn Fn() + Send + Sync>) {
        self.state.lock().unwrap().waker = Some(waker);
    }
}

/// Test-only synthetic USB hotplug source.
pub struct MockHotplug {
    rx: mpsc::Receiver<HotplugEvent>,
}

/// Controller paired with `MockHotplug` to inject synthetic `add`/`remove` events.
#[derive(Debug, Clone)]
pub struct MockHotplugController {
    tx: mpsc::Sender<HotplugEvent>,
}

impl MockHotplug {
    pub fn new() -> (Self, MockHotplugController) {
        let (tx, rx) = mpsc::channel();
        (Self { rx }, MockHotplugController { tx })
    }
}

impl MockHotplugController {
    pub fn emit_added(&self, devnode: Option<String>) {
        let _ = self.tx.send(HotplugEvent::Added { devnode });
    }

    pub fn emit_removed(&self, devnode: Option<String>) {
        let _ = self.tx.send(HotplugEvent::Removed { devnode });
    }
}

impl HotplugWatcher for MockHotplug {
    fn next_event(&mut self, timeout: Duration) -> Result<Option<HotplugEvent>, HotplugClosed> {
        match self.rx.recv_timeout(timeout) {
            Ok(ev) => Ok(Some(ev)),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(HotplugClosed),
        }
    }
}
