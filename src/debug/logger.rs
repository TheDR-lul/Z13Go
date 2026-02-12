//! Export raw HID report logs to file.

use crate::hid_layer::ReportData;
use std::io::Write;

pub fn export_raw_log(path: &std::path::Path, reports: &[ReportData]) -> std::io::Result<()> {
    let mut f = std::fs::File::create(path)?;
    for r in reports {
        writeln!(f, "{:02X?}", r.data)?;
    }
    Ok(())
}
