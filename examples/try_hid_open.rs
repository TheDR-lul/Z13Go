//! Try to open controller HID devices directly to check if XInput locks them.
//! Usage: cargo run --release --example try_hid_open

fn main() {
    println!("=== HID Direct Open Test ===\n");

    let api = match hidapi::HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            println!("Failed to init hidapi: {}", e);
            return;
        }
    };

    // Find all gamepad devices
    let gamepads: Vec<_> = api
        .device_list()
        .filter(|d| d.usage_page() == 0x01 && (d.usage() == 0x04 || d.usage() == 0x05))
        .collect();

    println!("Found {} gamepad HID interfaces\n", gamepads.len());

    for (i, dev) in gamepads.iter().enumerate() {
        let product = dev.product_string().unwrap_or("?");
        let serial = dev.serial_number().unwrap_or("?");
        let path = dev.path().to_string_lossy();

        println!(
            "#{} VID:{:04X} PID:{:04X} Serial:{} Product:{}",
            i + 1,
            dev.vendor_id(),
            dev.product_id(),
            serial,
            product,
        );
        println!("   Path: {}", if path.len() > 90 { &path[..90] } else { &path });

        // Try to open
        match api.open_path(dev.path()) {
            Ok(device) => {
                println!("   OPEN: SUCCESS!");

                // Try to read a report (non-blocking)
                let mut buf = [0u8; 256];
                match device.read_timeout(&mut buf, 100) {
                    Ok(0) => println!("   READ: No data (timeout)"),
                    Ok(n) => {
                        print!("   READ: {} bytes: ", n);
                        for b in &buf[..n.min(32)] {
                            print!("{:02X} ", b);
                        }
                        if n > 32 {
                            print!("...");
                        }
                        println!();
                    }
                    Err(e) => println!("   READ: Error - {}", e),
                }

                // Try non-blocking read
                device.set_blocking_mode(false).ok();
                std::thread::sleep(std::time::Duration::from_millis(50));
                match device.read(&mut buf) {
                    Ok(0) => println!("   NB_READ: No data"),
                    Ok(n) => {
                        print!("   NB_READ: {} bytes: ", n);
                        for b in &buf[..n.min(32)] {
                            print!("{:02X} ", b);
                        }
                        println!();
                    }
                    Err(e) => println!("   NB_READ: Error - {}", e),
                }

                // Get feature report (report ID 0)
                let mut feat = [0u8; 256];
                for report_id in [0x01u8, 0x02, 0x03, 0x10, 0x30, 0x80, 0x81] {
                    feat[0] = report_id;
                    match device.get_feature_report(&mut feat) {
                        Ok(n) => {
                            print!("   FEATURE[0x{:02X}]: {} bytes: ", report_id, n);
                            for b in &feat[..n.min(20)] {
                                print!("{:02X} ", b);
                            }
                            println!();
                        }
                        Err(_) => {} // Skip errors silently
                    }
                }
            }
            Err(e) => {
                println!("   OPEN: FAILED - {}", e);
            }
        }
        println!();
    }

    // Also try to find ALL devices with the controller VID/PID, not just gamepads
    println!("--- All HID collections for VID:045E PID:02E0 ---");
    let all_xbox: Vec<_> = api
        .device_list()
        .filter(|d| d.vendor_id() == 0x045E && d.product_id() == 0x02E0)
        .collect();

    for (i, dev) in all_xbox.iter().enumerate() {
        println!(
            "  #{} UsagePage:0x{:04X} Usage:0x{:04X} IF:{}",
            i + 1,
            dev.usage_page(),
            dev.usage(),
            dev.interface_number(),
        );
    }

    println!("\n=== Done ===");
}
