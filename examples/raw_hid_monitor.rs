//! Raw HID monitor for Legion Go 2 controllers.
//!
//! PREREQUISITES: Run disable_xinput.ps1 as Administrator first!
//! Otherwise XInput driver will consume all reports and we get nothing.
//!
//! This tool reads raw HID reports and shows a hex dump.
//! Press buttons/sticks/triggers on the controller to see which bytes change.
//!
//! Usage: cargo run --release --example raw_hid_monitor

use std::time::{Duration, Instant};

const TARGET_VID: u16 = 0x045E;
const TARGET_PID: u16 = 0x02E0;

fn main() {
    println!("=== Raw HID Monitor for Legion Go 2 ===");
    println!("Make sure you ran disable_xinput.ps1 as Admin first!\n");

    let api = match hidapi::HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            println!("Failed to init hidapi: {}", e);
            return;
        }
    };

    // Find controller HID devices
    let gamepads: Vec<_> = api
        .device_list()
        .filter(|d| d.vendor_id() == TARGET_VID && d.product_id() == TARGET_PID)
        .collect();

    if gamepads.is_empty() {
        println!("No controllers found (VID:{:04X} PID:{:04X}).", TARGET_VID, TARGET_PID);
        println!("Make sure controllers are connected via Bluetooth.");
        return;
    }

    println!("Found {} HID interface(s):\n", gamepads.len());
    for (i, dev) in gamepads.iter().enumerate() {
        let serial = dev.serial_number().unwrap_or("?");
        let product = dev.product_string().unwrap_or("?");
        println!(
            "  #{} Serial:{} Product:{} UsagePage:0x{:04X} Usage:0x{:04X}",
            i + 1,
            serial,
            product,
            dev.usage_page(),
            dev.usage(),
        );
    }

    // Open all controller devices
    let mut devices: Vec<(String, hidapi::HidDevice)> = Vec::new();
    for dev_info in &gamepads {
        let serial = dev_info.serial_number().unwrap_or("?").to_string();
        match api.open_path(dev_info.path()) {
            Ok(device) => {
                device.set_blocking_mode(false).ok();
                println!("\nOpened: {} (serial {})", dev_info.product_string().unwrap_or("?"), serial);
                devices.push((serial, device));
            }
            Err(e) => {
                println!("\nFailed to open serial {}: {}", serial, e);
                println!("Is XInput still enabled? Run disable_xinput.ps1 as Admin.");
            }
        }
    }

    if devices.is_empty() {
        println!("\nNo devices could be opened. Exiting.");
        return;
    }

    println!("\n--- Reading reports (Ctrl+C to stop) ---");
    println!("Press buttons, move sticks, pull triggers to see changes.\n");

    // Previous reports for diff highlighting
    let mut prev_reports: Vec<Vec<u8>> = vec![Vec::new(); devices.len()];
    let mut report_counts: Vec<u64> = vec![0; devices.len()];
    let mut buf = [0u8; 512];
    let start = Instant::now();
    let mut last_print = Instant::now();

    loop {
        let mut any_data = false;

        for (idx, (serial, device)) in devices.iter().enumerate() {
            match device.read(&mut buf) {
                Ok(0) => {} // No data
                Ok(n) => {
                    any_data = true;
                    report_counts[idx] += 1;
                    let report = buf[..n].to_vec();
                    let elapsed = start.elapsed().as_secs_f32();

                    // Print header
                    print!(
                        "[{:8.2}s] Dev#{} ({}) Report #{:<6} ({} bytes): ",
                        elapsed,
                        idx,
                        &serial[serial.len().saturating_sub(4)..],
                        report_counts[idx],
                        n,
                    );

                    // Print hex with diff highlighting
                    let prev = &prev_reports[idx];
                    for (i, &byte) in report.iter().enumerate() {
                        let changed = prev.get(i).map(|&p| p != byte).unwrap_or(true);
                        if changed {
                            // ANSI bright yellow for changed bytes
                            print!("\x1b[93m{:02X}\x1b[0m ", byte);
                        } else {
                            print!("{:02X} ", byte);
                        }

                        // Add separator every 8 bytes
                        if (i + 1) % 8 == 0 && i + 1 < n {
                            print!("| ");
                        }
                    }
                    println!();

                    // Also print as decimal for axis values
                    if n >= 10 {
                        print!("         Bytes as i16 pairs: ");
                        let mut i = 0;
                        while i + 1 < n {
                            let val = i16::from_le_bytes([report[i], report[i + 1]]);
                            let changed = prev.len() > i + 1 && (prev[i] != report[i] || prev[i + 1] != report[i + 1]);
                            if changed {
                                print!("\x1b[93m[{}:{:>6}]\x1b[0m ", i, val);
                            } else {
                                print!("[{}:{:>6}] ", i, val);
                            }
                            i += 2;
                        }
                        println!();
                    }

                    prev_reports[idx] = report;
                }
                Err(e) => {
                    if last_print.elapsed() > Duration::from_secs(5) {
                        println!("Dev#{} read error: {}", idx, e);
                        last_print = Instant::now();
                    }
                }
            }
        }

        if !any_data {
            std::thread::sleep(Duration::from_millis(1));
        }

        // Periodic status if no data for a while
        if last_print.elapsed() > Duration::from_secs(10) {
            println!(
                "[{:8.2}s] Waiting for data... (reports: {:?})",
                start.elapsed().as_secs_f32(),
                report_counts,
            );
            last_print = Instant::now();
        } else if any_data {
            last_print = Instant::now();
        }
    }
}
