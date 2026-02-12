//! Probe: try to READ raw HID input reports from the controller.
//!
//! xinputhid blocks WRITES (output/feature reports), but it might
//! pass through raw INPUT reports on the read side. If so, we can
//! access buttons that XInput hides (ZL, ZR, SL, SR, paddles, gyro).
//!
//! Also enumerates ALL top-level collections for VID:045E PID:02E0
//! to find any secondary interface that xinputhid doesn't claim.

use std::time::{Duration, Instant};

fn main() {
    println!("=== HID Read Probe for Legion Go 2 Controllers ===\n");

    let api = hidapi::HidApi::new().expect("Failed to init hidapi");

    // Find all interfaces for our controllers
    let target_vid: u16 = 0x045E;
    let target_pid: u16 = 0x02E0;

    let devices: Vec<_> = api.device_list()
        .filter(|d| d.vendor_id() == target_vid && d.product_id() == target_pid)
        .collect();

    println!("Found {} HID interface(s) for VID:{:04X} PID:{:04X}\n",
        devices.len(), target_vid, target_pid);

    if devices.is_empty() {
        println!("No devices found! Are controllers connected?");
        wait_exit();
        return;
    }

    // List all interfaces with details
    for (i, dev) in devices.iter().enumerate() {
        let serial = dev.serial_number().unwrap_or("?");
        let product = dev.product_string().unwrap_or("?");
        let iface = dev.interface_number();
        let usage_page = dev.usage_page();
        let usage = dev.usage();
        let path = dev.path().to_string_lossy();

        println!("[{}] Serial:{} Iface:{} UsagePage:0x{:04X} Usage:0x{:04X}",
            i, serial, iface, usage_page, usage);
        println!("    Product: {}", product);
        println!("    Path: {}", if path.len() > 100 { &path[..100] } else { &path });
        println!();
    }

    // Try to open each interface and read
    for (i, dev) in devices.iter().enumerate() {
        let serial = dev.serial_number().unwrap_or("?");
        let usage_page = dev.usage_page();
        let usage = dev.usage();

        println!("--- Interface {} (Serial:{}, UP:0x{:04X} U:0x{:04X}) ---",
            i, serial, usage_page, usage);

        let device = match dev.open_device(&api) {
            Ok(d) => {
                println!("  [OK] Opened successfully");
                d
            }
            Err(e) => {
                println!("  [FAIL] Cannot open: {}", e);
                println!();
                continue;
            }
        };

        // Get HID info
        if let Ok(mfg) = device.get_manufacturer_string() {
            if let Some(s) = mfg { println!("  Manufacturer: {}", s); }
        }
        if let Ok(prod) = device.get_product_string() {
            if let Some(s) = prod { println!("  Product: {}", s); }
        }

        // Try to read with short timeout
        println!("  Attempting to read input reports (2 seconds)...");
        let mut buf = [0u8; 512];
        let start = Instant::now();
        let mut report_count = 0;
        let mut unique_report_ids = std::collections::HashSet::new();
        let mut last_data: Vec<u8> = Vec::new();

        // Non-blocking mode first
        let _ = device.set_blocking_mode(false);

        while start.elapsed() < Duration::from_secs(2) {
            match device.read_timeout(&mut buf, 50) {
                Ok(0) => {
                    // No data available
                    std::thread::sleep(Duration::from_millis(1));
                }
                Ok(n) => {
                    report_count += 1;
                    let data = &buf[..n];
                    unique_report_ids.insert(if n > 0 { data[0] } else { 0xFF });

                    // Print first few reports fully, then just count
                    if report_count <= 5 || data != last_data.as_slice() {
                        print!("  Report #{:>4} ({:>3} bytes) ID:0x{:02X} | ",
                            report_count, n, if n > 0 { data[0] } else { 0 });
                        let show_len = n.min(32);
                        for b in &data[..show_len] {
                            print!("{:02X} ", b);
                        }
                        if n > show_len {
                            print!("... (+{} bytes)", n - show_len);
                        }
                        println!();
                    }
                    last_data = data.to_vec();
                }
                Err(e) => {
                    println!("  Read error: {}", e);
                    break;
                }
            }
        }

        if report_count > 0 {
            println!("  *** Got {} reports! Report IDs: {:?} ***",
                report_count, unique_report_ids);
        } else {
            println!("  No input reports received in 2 seconds.");
        }

        // Now try with blocking mode and a longer read
        println!("  Trying blocking read (1 second timeout)...");
        let _ = device.set_blocking_mode(true);

        match device.read_timeout(&mut buf, 1000) {
            Ok(0) => println!("  Blocking read: timeout (0 bytes)"),
            Ok(n) => {
                let data = &buf[..n];
                print!("  Blocking read: {} bytes | ", n);
                let show_len = n.min(48);
                for b in &data[..show_len] {
                    print!("{:02X} ", b);
                }
                if n > show_len {
                    print!("... (+{})", n - show_len);
                }
                println!();

                // Parse Joy-Con report if it looks like one
                parse_joycon_report(data);
            }
            Err(e) => println!("  Blocking read error: {}", e),
        }

        // Try GET_INPUT_REPORT (HID feature to poll for a report)
        println!("  Trying get_input_report...");
        let mut feature_buf = [0u8; 256];
        // Try various report IDs
        for rid in [0x00, 0x01, 0x21, 0x30, 0x3F] {
            feature_buf[0] = rid;
            match device.get_feature_report(&mut feature_buf) {
                Ok(n) => {
                    print!("  Feature report 0x{:02X}: {} bytes | ", rid, n);
                    for b in &feature_buf[..n.min(32)] {
                        print!("{:02X} ", b);
                    }
                    println!();
                }
                Err(_) => {
                    // Silently skip - expected to fail
                }
            }
        }

        println!();
    }

    // Interactive mode: read from first device that works, showing all data
    println!("=== Interactive Read Mode ===");
    println!("Will read from first openable device for 15 seconds.");
    println!("Press buttons and move sticks on the RIGHT controller!\n");

    // Try to find the right device (usually the one with UsagePage 0x0001 Usage 0x0005 = Gamepad)
    let target_dev = devices.iter()
        .find(|d| d.usage_page() == 0x0001 && d.usage() == 0x0005)
        .or_else(|| devices.first());

    if let Some(dev) = target_dev {
        match dev.open_device(&api) {
            Ok(device) => {
                let _ = device.set_blocking_mode(false);
                let start = Instant::now();
                let mut prev_data: Vec<u8> = Vec::new();
                let mut total = 0u32;
                let mut changed = 0u32;

                while start.elapsed() < Duration::from_secs(15) {
                    let mut buf = [0u8; 512];
                    match device.read_timeout(&mut buf, 100) {
                        Ok(0) => continue,
                        Ok(n) => {
                            total += 1;
                            let data = buf[..n].to_vec();
                            if data != prev_data {
                                changed += 1;
                                // Show changed bytes highlighted
                                let elapsed = start.elapsed().as_secs_f32();
                                print!("[{:>6.1}s] #{:<5} ({} bytes) ", elapsed, changed, n);

                                for (j, &b) in data.iter().enumerate() {
                                    let was_different = prev_data.get(j).map_or(true, |&prev| prev != b);
                                    if was_different && !prev_data.is_empty() {
                                        // Changed byte - highlight
                                        print!("\x1b[1;33m{:02X}\x1b[0m ", b);
                                    } else {
                                        print!("{:02X} ", b);
                                    }
                                    if j >= 31 {
                                        print!("...");
                                        break;
                                    }
                                }
                                println!();

                                // Parse if it looks like Joy-Con data
                                if changed <= 3 || data[0] == 0x3F || data[0] == 0x30 || data[0] == 0x21 {
                                    parse_joycon_report(&data);
                                }

                                prev_data = data;
                            }
                        }
                        Err(e) => {
                            println!("Read error: {}", e);
                            break;
                        }
                    }
                }

                println!("\n  Total reports: {}, Changed: {}", total, changed);
            }
            Err(e) => println!("Could not open device: {}", e),
        }
    }

    println!("\n=== Done ===");
    wait_exit();
}

fn parse_joycon_report(data: &[u8]) {
    if data.is_empty() { return; }

    match data[0] {
        0x3F => {
            // Joy-Con simple report (default mode)
            if data.len() >= 12 {
                let buttons1 = data[1]; // Main buttons byte
                let buttons2 = data[2]; // Shared buttons byte
                let hat = data[3];      // Hat switch

                println!("    [0x3F Simple] btn1:0x{:02X} btn2:0x{:02X} hat:{} stickL:({},{}) stickR:({},{})",
                    buttons1, buttons2, hat,
                    data[4], data[5], data[6], data[7]);

                // Decode buttons for right Joy-Con
                let mut btns = Vec::new();
                if buttons1 & 0x01 != 0 { btns.push("Y"); }
                if buttons1 & 0x02 != 0 { btns.push("X"); }
                if buttons1 & 0x04 != 0 { btns.push("B"); }
                if buttons1 & 0x08 != 0 { btns.push("A"); }
                if buttons1 & 0x10 != 0 { btns.push("SR"); }
                if buttons1 & 0x20 != 0 { btns.push("SL"); }
                if buttons1 & 0x40 != 0 { btns.push("R"); }
                if buttons1 & 0x80 != 0 { btns.push("ZR"); }
                // Also check for left Joy-Con buttons
                if buttons1 & 0x01 != 0 { /* Down for left */ }
                // Shared buttons
                if buttons2 & 0x01 != 0 { btns.push("Minus"); }
                if buttons2 & 0x02 != 0 { btns.push("Plus"); }
                if buttons2 & 0x04 != 0 { btns.push("RStick"); }
                if buttons2 & 0x08 != 0 { btns.push("LStick"); }
                if buttons2 & 0x10 != 0 { btns.push("Home"); }
                if buttons2 & 0x20 != 0 { btns.push("Capture"); }
                if !btns.is_empty() {
                    println!("    Buttons: {}", btns.join(" + "));
                }
            }
        }
        0x21 | 0x30 | 0x31 => {
            // Joy-Con standard full report
            if data.len() >= 13 {
                let timer = data[1];
                let battery = data[2];
                let btn_right = data[3]; // Right buttons: Y X B A SR SL R ZR
                let btn_shared = data[4]; // Shared: - + RStick LStick Home Capture
                let btn_left = data[5]; // Left buttons: Down Up Right Left SR SL L ZL

                println!("    [0x{:02X} Full] timer:{} batt:0x{:02X} btnR:0x{:02X} btnS:0x{:02X} btnL:0x{:02X}",
                    data[0], timer, battery, btn_right, btn_shared, btn_left);

                // Stick data (12-bit packed)
                let lx = (data[6] as u16) | (((data[7] as u16) & 0x0F) << 8);
                let ly = (((data[7] as u16) >> 4) & 0x0F) | ((data[8] as u16) << 4);
                let rx = (data[9] as u16) | (((data[10] as u16) & 0x0F) << 8);
                let ry = (((data[10] as u16) >> 4) & 0x0F) | ((data[11] as u16) << 4);
                println!("    Sticks: L({},{}) R({},{})", lx, ly, rx, ry);

                // IMU if present
                if data.len() >= 49 {
                    let accel_x = i16::from_le_bytes([data[13], data[14]]);
                    let accel_y = i16::from_le_bytes([data[15], data[16]]);
                    let accel_z = i16::from_le_bytes([data[17], data[18]]);
                    let gyro_x = i16::from_le_bytes([data[19], data[20]]);
                    let gyro_y = i16::from_le_bytes([data[21], data[22]]);
                    let gyro_z = i16::from_le_bytes([data[23], data[24]]);
                    println!("    IMU: accel({},{},{}) gyro({},{},{})",
                        accel_x, accel_y, accel_z, gyro_x, gyro_y, gyro_z);
                }
            }
        }
        _ => {
            // Unknown report ID
            if data.len() > 1 {
                println!("    [0x{:02X} Unknown] {} bytes", data[0], data.len());
            }
        }
    }
}

fn wait_exit() {
    println!("\nPress Enter to exit...");
    let mut buf = String::new();
    let _ = std::io::stdin().read_line(&mut buf);
}
