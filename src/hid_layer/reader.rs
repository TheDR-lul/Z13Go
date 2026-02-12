//! Read HID input reports via hidapi (non-blocking when data available).

use crate::hid_layer::types::ReportData;
use anyhow::Result;
use std::time::Instant;

const MAX_REPORT_LEN: usize = 256;

/// Reads input reports from an open HidDevice.
pub struct HidReportReader {
    report_len: usize,
}

impl HidReportReader {
    pub fn new(report_len: usize) -> Self {
        Self {
            report_len: report_len.clamp(1, MAX_REPORT_LEN),
        }
    }

    /// Read one input report. Blocks up to timeout_ms. First byte = report ID if used.
    pub fn read(&self, device: &hidapi::HidDevice, timeout_ms: i32) -> Result<Option<ReportData>> {
        let mut buf = vec![0u8; self.report_len];
        let n = device.read_timeout(&mut buf[..], timeout_ms)?;
        if n == 0 {
            return Ok(None);
        }
        let report_id = buf.first().copied().unwrap_or(0);
        let data = buf[..n].to_vec();
        Ok(Some(ReportData {
            report_id,
            data,
            timestamp: Instant::now(),
        }))
    }
}
