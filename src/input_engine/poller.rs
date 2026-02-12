//! High-frequency (250Hz) polling thread for one HID device.

use crate::hid_layer::{HidReportReader, ReportData};
use crate::input_engine::state::{ControllerState, ControllerSide, SharedControllerState};
use crossbeam_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const POLL_INTERVAL_MS: u64 = 4; // ~250 Hz
const READ_TIMEOUT_MS: i32 = 2;

pub struct PollerHandle {
    stop: Arc<AtomicBool>,
    join_handle: Option<thread::JoinHandle<()>>,
}

impl PollerHandle {
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.join_handle.take() {
            let _ = h.join();
        }
    }
}

/// Start a dedicated thread that polls the device and updates shared state + sends raw reports.
pub fn start_poller(
    device: hidapi::HidDevice,
    report_len: usize,
    side: ControllerSide,
    state: SharedControllerState,
    raw_tx: Option<Sender<ReportData>>,
) -> PollerHandle {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_clone = stop.clone();

    let join_handle = thread::spawn(move || {
        let reader = HidReportReader::new(report_len);
        let mut last = Instant::now();
        while !stop_clone.load(Ordering::SeqCst) {
            let now = Instant::now();
            if let Ok(Some(report)) = reader.read(&device, READ_TIMEOUT_MS) {
                if let Some(ref tx) = raw_tx {
                    let _ = tx.try_send(report.clone());
                }
                let mut st = state.write();
                st.raw_report = report.data.clone();
                st.last_report_ts = Some(report.timestamp);
                st.report_count = st.report_count.wrapping_add(1);
                st.side = side;
            }
            let elapsed = now.duration_since(last);
            let target = Duration::from_millis(POLL_INTERVAL_MS);
            if elapsed < target {
                thread::sleep(target - elapsed);
            }
            last = Instant::now();
        }
    });

    PollerHandle {
        stop,
        join_handle: Some(join_handle),
    }
}
