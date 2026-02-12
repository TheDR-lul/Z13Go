//! Comprehensive debug tool for Legion Go controllers.
//! Usage:
//!   cargo run --example debug_controller -- list          # List all HID devices
//!   cargo run --example debug_controller -- legion        # List only Legion/Xbox BT controllers
//!   cargo run --example debug_controller -- open <index>  # Open device by index and read reports
//!   cargo run --example debug_controller -- read <path>   # Open by path and read reports
//!   cargo run --example debug_controller -- monitor       # Open all Legion controllers, read continuously

use std::time::{Duration, Instant};

const KNOWN_VID_PID: &[(u16, u16)] = &[
    (0x17EF, 0x6182), // Legion Go 1 USB
    (0x045E, 0x02E0), // Legion Go 2 BT XInput
];

fn is_legion(vid: u16, pid: u16) -> bool {
    KNOWN_VID_PID.iter().any(|&(v, p)| v == vid && p == pid)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("legion");

    match cmd {
        "list" => cmd_list(false),
        "legion" => cmd_list(true),
        "open" => {
            let idx: usize = args
                .get(2)
                .and_then(|s| s.parse().ok())
                .expect("Usage: debug_controller open <index>");
            cmd_open_by_index(idx);
        }
        "read" => {
            let path = args
                .get(2)
                .expect("Usage: debug_controller read <device_path>");
            cmd_read_by_path(path);
        }
        "monitor" => cmd_monitor(),
        "keepalive" => cmd_keepalive(),
        _ => {
            eprintln!("Unknown command: {}", cmd);
            eprintln!("Commands: list, legion, open <idx>, read <path>, monitor, keepalive");
        }
    }
}

fn cmd_list(legion_only: bool) {
    let api = hidapi::HidApi::new().expect("hidapi init");
    println!(
        "=== HID devices ({}) ===\n",
        if legion_only { "Legion only" } else { "all" }
    );
    let mut idx = 0;
    for info in api.device_list() {
        let vid = info.vendor_id();
        let pid = info.product_id();
        if legion_only && !is_legion(vid, pid) {
            continue;
        }
        let path = info.path().to_string_lossy();
        let product = info.product_string().unwrap_or("(none)");
        let mfg = info.manufacturer_string().unwrap_or("(none)");
        let serial = info.serial_number().unwrap_or("(none)");
        let usage_page = info.usage_page();
        let usage = info.usage();
        let iface = info.interface_number();

        println!(
            "#{:<3} VID:{:04X} PID:{:04X}  UP:{:04X} U:{:04X}  IF:{}",
            idx, vid, pid, usage_page, usage, iface
        );
        println!("     Product:  {}", product);
        println!("     Mfg:      {}", mfg);
        println!("     Serial:   {}", serial);
        println!("     Path:     {}", path);

        // Try to determine BT type from path
        let path_upper = path.to_uppercase();
        if path_upper.contains("BTHENUM") || path_upper.contains("{00001124") {
            println!("     Transport: Bluetooth Classic");
        } else if path_upper.contains("BTHLE") || path_upper.contains("{00001812") {
            println!("     Transport: Bluetooth LE");
        } else {
            println!("     Transport: USB / Unknown");
        }
        println!();
        idx += 1;
    }
    println!("Total: {} device(s)", idx);
}

fn cmd_open_by_index(target_idx: usize) {
    let api = hidapi::HidApi::new().expect("hidapi init");
    let mut idx = 0;
    for info in api.device_list() {
        if !is_legion(info.vendor_id(), info.product_id()) {
            continue;
        }
        if idx == target_idx {
            let path = info.path().to_string_lossy().to_string();
            println!("Opening device #{}: {}", idx, path);
            println!(
                "  VID:{:04X} PID:{:04X} Serial:{}",
                info.vendor_id(),
                info.product_id(),
                info.serial_number().unwrap_or("(none)")
            );
            cmd_read_by_path(&path);
            return;
        }
        idx += 1;
    }
    eprintln!("Device index {} not found (total legion devices: {})", target_idx, idx);
}

fn cmd_read_by_path(path: &str) {
    let api = hidapi::HidApi::new().expect("hidapi init");
    let path_c = std::ffi::CString::new(path).expect("CString");
    println!("Attempting to open: {}", path);

    match api.open_path(path_c.as_c_str()) {
        Ok(device) => {
            println!("SUCCESS: Device opened!");
            if let Ok(Some(mfg)) = device.get_manufacturer_string() {
                println!("  Manufacturer: {}", mfg);
            }
            if let Ok(Some(prod)) = device.get_product_string() {
                println!("  Product: {}", prod);
            }
            if let Ok(Some(serial)) = device.get_serial_number_string() {
                println!("  Serial: {}", serial);
            }

            // Set non-blocking mode
            device.set_blocking_mode(false).ok();

            println!("\nReading reports (30 seconds, non-blocking)...\n");
            let mut buf = [0u8; 256];
            let start = Instant::now();
            let mut report_count = 0u64;
            let mut last_print = Instant::now();
            let mut last_report: Vec<u8> = Vec::new();

            while start.elapsed() < Duration::from_secs(30) {
                match device.read_timeout(&mut buf, 10) {
                    Ok(0) => {
                        // No data available (non-blocking)
                    }
                    Ok(n) => {
                        report_count += 1;
                        let data = buf[..n].to_vec();
                        if data != last_report || last_print.elapsed() > Duration::from_secs(1) {
                            print_report(report_count, &data);
                            last_report = data;
                            last_print = Instant::now();
                        }
                    }
                    Err(e) => {
                        eprintln!("  Read error: {} (device may have disconnected)", e);
                        std::thread::sleep(Duration::from_millis(500));
                    }
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            println!(
                "\nDone. {} reports in {:.1}s ({:.1} reports/sec)",
                report_count,
                start.elapsed().as_secs_f64(),
                report_count as f64 / start.elapsed().as_secs_f64()
            );
        }
        Err(e) => {
            eprintln!("FAILED to open device: {}", e);
            eprintln!("This is likely because the XInput driver has exclusive access.");
            eprintln!("Try: the controller may need to be in a different mode,");
            eprintln!("or you may need to use XInput API instead of raw HID.");
        }
    }
}

fn cmd_monitor() {
    let api = hidapi::HidApi::new().expect("hidapi init");
    let mut devices: Vec<(String, String, u16, u16)> = Vec::new(); // (path, serial, vid, pid)

    for info in api.device_list() {
        if !is_legion(info.vendor_id(), info.product_id()) {
            continue;
        }
        devices.push((
            info.path().to_string_lossy().to_string(),
            info.serial_number().unwrap_or("unknown").to_string(),
            info.vendor_id(),
            info.product_id(),
        ));
    }

    if devices.is_empty() {
        eprintln!("No Legion controllers found!");
        return;
    }

    println!("Found {} Legion controller(s):", devices.len());
    for (i, (path, serial, vid, pid)) in devices.iter().enumerate() {
        println!(
            "  #{}: VID:{:04X} PID:{:04X} Serial:{} Path:{}",
            i, vid, pid, serial, path
        );
    }

    println!("\nOpening all devices for monitoring (60 seconds)...\n");

    let mut handles: Vec<Option<hidapi::HidDevice>> = Vec::new();
    for (path, serial, _, _) in &devices {
        let path_c = std::ffi::CString::new(path.as_str()).unwrap();
        match api.open_path(path_c.as_c_str()) {
            Ok(dev) => {
                dev.set_blocking_mode(false).ok();
                println!("  Opened: serial={}", serial);
                handles.push(Some(dev));
            }
            Err(e) => {
                eprintln!("  FAILED to open serial={}: {}", serial, e);
                handles.push(None);
            }
        }
    }

    let start = Instant::now();
    let mut buf = [0u8; 256];
    let mut counts = vec![0u64; devices.len()];
    let mut last_data: Vec<Vec<u8>> = vec![Vec::new(); devices.len()];

    while start.elapsed() < Duration::from_secs(60) {
        for (i, handle) in handles.iter().enumerate() {
            if let Some(dev) = handle {
                match dev.read_timeout(&mut buf, 5) {
                    Ok(0) => {}
                    Ok(n) => {
                        counts[i] += 1;
                        let data = buf[..n].to_vec();
                        if data != last_data[i] {
                            println!(
                                "[{:>6.1}s] Controller #{} (serial={}):",
                                start.elapsed().as_secs_f64(),
                                i,
                                devices[i].1
                            );
                            print_report(counts[i], &data);
                            last_data[i] = data;
                        }
                    }
                    Err(e) => {
                        if counts[i] > 0 {
                            // Was working before -> disconnected
                            eprintln!(
                                "[{:>6.1}s] Controller #{} DISCONNECTED: {}",
                                start.elapsed().as_secs_f64(),
                                i,
                                e
                            );
                        }
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }

    println!("\n=== Monitor results ===");
    for (i, count) in counts.iter().enumerate() {
        let rate = *count as f64 / start.elapsed().as_secs_f64();
        println!(
            "  Controller #{} (serial={}): {} reports ({:.1}/sec)",
            i, devices[i].1, count, rate
        );
    }
}

fn cmd_keepalive() {
    println!("Keep-alive mode: continuously scan and read from all Legion controllers.");
    println!("Press Ctrl+C to stop.\n");

    loop {
        let api = match hidapi::HidApi::new() {
            Ok(a) => a,
            Err(e) => {
                eprintln!("hidapi init error: {}, retrying in 2s...", e);
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
        };

        let mut devices: Vec<(String, String)> = Vec::new();
        for info in api.device_list() {
            if !is_legion(info.vendor_id(), info.product_id()) {
                continue;
            }
            devices.push((
                info.path().to_string_lossy().to_string(),
                info.serial_number().unwrap_or("unknown").to_string(),
            ));
        }

        if devices.is_empty() {
            println!("[{}] No controllers found, rescanning in 3s...", 
                chrono_now());
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }

        println!("[{}] Found {} controller(s), opening...", chrono_now(), devices.len());

        let mut handles: Vec<(hidapi::HidDevice, String)> = Vec::new();
        for (path, serial) in &devices {
            let path_c = std::ffi::CString::new(path.as_str()).unwrap();
            match api.open_path(path_c.as_c_str()) {
                Ok(dev) => {
                    dev.set_blocking_mode(false).ok();
                    println!("  Opened: serial={}", serial);
                    handles.push((dev, serial.clone()));
                }
                Err(e) => {
                    eprintln!("  Failed: serial={} error={}", serial, e);
                }
            }
        }

        if handles.is_empty() {
            println!("  No devices could be opened, retrying in 3s...");
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }

        // Read loop - keep going until all devices disconnect
        let mut buf = [0u8; 256];
        let mut alive = vec![true; handles.len()];
        let mut last_activity: Vec<Instant> = vec![Instant::now(); handles.len()];
        let mut counts = vec![0u64; handles.len()];
        let session_start = Instant::now();

        loop {
            let mut any_alive = false;
            for (i, (dev, serial)) in handles.iter().enumerate() {
                if !alive[i] {
                    continue;
                }
                match dev.read_timeout(&mut buf, 5) {
                    Ok(0) => {
                        // Check timeout
                        if last_activity[i].elapsed() > Duration::from_secs(10) {
                            println!(
                                "[{}] Controller serial={} no data for 10s, marking inactive",
                                chrono_now(),
                                serial
                            );
                            alive[i] = false;
                        } else {
                            any_alive = true;
                        }
                    }
                    Ok(_n) => {
                        counts[i] += 1;
                        last_activity[i] = Instant::now();
                        any_alive = true;
                    }
                    Err(e) => {
                        println!(
                            "[{}] Controller serial={} error: {} (disconnected?)",
                            chrono_now(),
                            serial,
                            e
                        );
                        alive[i] = false;
                    }
                }
            }

            // Print status every 5 seconds
            if session_start.elapsed().as_secs() % 5 == 0
                && session_start.elapsed().subsec_millis() < 10
            {
                for (i, (_, serial)) in handles.iter().enumerate() {
                    let rate = counts[i] as f64 / session_start.elapsed().as_secs_f64().max(0.1);
                    println!(
                        "  [status] serial={} alive={} reports={} rate={:.0}/s",
                        serial, alive[i], counts[i], rate
                    );
                }
            }

            if !any_alive {
                println!(
                    "[{}] All controllers disconnected, rescanning...",
                    chrono_now()
                );
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }

        std::thread::sleep(Duration::from_secs(2));
    }
}

fn print_report(count: u64, data: &[u8]) {
    let hex: Vec<String> = data.iter().map(|b| format!("{:02X}", b)).collect();
    let display = if hex.len() > 32 {
        format!("{} ... ({} bytes)", hex[..32].join(" "), data.len())
    } else {
        hex.join(" ")
    };
    println!("  Report #{:>6}: [{}]", count, display);

    // Try to decode as standard Xbox BT gamepad if data looks right
    if data.len() >= 16 {
        decode_xbox_bt_report(data);
    }
}

fn decode_xbox_bt_report(data: &[u8]) {
    // Standard Xbox BT gamepad report format (report ID 0x01):
    // Byte 0: Report ID (0x01)
    // Byte 1-2: LX (16-bit)
    // Byte 3-4: LY (16-bit)
    // Byte 5-6: RX (16-bit)
    // Byte 7-8: RY (16-bit)
    // Byte 9-10: LT (10-bit) RT (10-bit)
    // Byte 11-12: Buttons
    // Byte 13: Hat switch
    if data.len() < 14 {
        return;
    }

    let report_id = data[0];
    if report_id != 0x01 {
        println!("           (report ID: 0x{:02X}, not standard gamepad)", report_id);
        return;
    }

    let lx = u16::from_le_bytes([data[1], data[2]]);
    let ly = u16::from_le_bytes([data[3], data[4]]);
    let rx = u16::from_le_bytes([data[5], data[6]]);
    let ry = u16::from_le_bytes([data[7], data[8]]);
    let lt = u16::from_le_bytes([data[9], data[10]]) & 0x3FF;
    let rt = (u16::from_le_bytes([data[10], data[11]]) >> 2) & 0x3FF;
    let buttons = u16::from_le_bytes([data[11], data[12]]);
    let hat = data[13];

    println!(
        "           LStick:({:5},{:5}) RStick:({:5},{:5}) LT:{:4} RT:{:4} Btn:0x{:04X} Hat:{}",
        lx, ly, rx, ry, lt, rt, buttons, hat
    );
}

fn chrono_now() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() % 86400;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{:02}:{:02}:{:02}", h, m, s)
}
