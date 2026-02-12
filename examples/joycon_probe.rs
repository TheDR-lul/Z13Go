//! Probe the Legion Go 2 HID device to understand what it accepts.
//! Tries various report IDs, sizes, and approaches.

use std::time::Duration;

fn main() {
    println!("=== HID Device Probe ===\n");

    let api = hidapi::HidApi::new().expect("hidapi init");

    // Find target device
    let target = api.device_list()
        .find(|d| d.vendor_id() == 0x045E && d.product_id() == 0x02E0)
        .expect("Controller not found");

    println!("Found: VID:{:04X} PID:{:04X} '{}'",
        target.vendor_id(), target.product_id(),
        target.product_string().unwrap_or("?"));
    println!("Path: {}", target.path().to_string_lossy());
    println!("Serial: {}", target.serial_number().unwrap_or("?"));
    println!("Usage: page=0x{:04X} usage=0x{:04X}", target.usage_page(), target.usage());

    let device = target.open_device(&api).expect("Cannot open device");
    println!("[OK] Device opened\n");

    // Try to get HID report descriptor info
    // On Windows, we can't easily get the raw descriptor, but we can probe

    // Test 1: Try reading (blocking, short timeout)
    println!("--- Test 1: Read input reports ---");
    let _ = device.set_blocking_mode(false);
    for attempt in 0..10 {
        let mut buf = [0u8; 128];
        match device.read_timeout(&mut buf, 50) {
            Ok(n) if n > 0 => {
                print!("  [{}] {} bytes, ID=0x{:02X}: ", attempt, n, buf[0]);
                for b in &buf[..n.min(32)] {
                    print!("{:02X} ", b);
                }
                println!();
            }
            Ok(_) => {}
            Err(e) => {
                println!("  Read error: {}", e);
                break;
            }
        }
    }

    // Test 2: Try various output report IDs and sizes
    println!("\n--- Test 2: Probe output reports ---");

    // Xbox controller output report is typically Report ID 0x00 or 0x03, size varies
    // Standard Xbox One BT output for vibration:
    //   [0x03, 0x0F, 0x00, 0x00, left_motor, right_motor, ...]
    let test_packets: Vec<(String, Vec<u8>)> = vec![
        // Xbox vibration format
        ("Xbox vibration (ID=0x03, 9 bytes)".into(),
         vec![0x03, 0x0F, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]),
        // Same but bigger
        ("Xbox vibration (ID=0x03, 16 bytes)".into(), {
            let mut v = vec![0u8; 16];
            v[0] = 0x03;
            v[1] = 0x0F;
            v
        }),
        // ID=0x00 (some devices use this)
        ("ID=0x00, 8 bytes".into(), vec![0x00; 8]),
        ("ID=0x00, 16 bytes".into(), vec![0x00; 16]),
        ("ID=0x00, 49 bytes".into(), vec![0x00; 49]),
        // Joy-Con output report 0x01
        ("Joy-Con subcmd (ID=0x01, 49 bytes)".into(), {
            let mut v = vec![0u8; 49];
            v[0] = 0x01;
            v[1] = 0x00; // counter
            v[2] = 0x00; v[3] = 0x01; v[4] = 0x40; v[5] = 0x40;
            v[6] = 0x00; v[7] = 0x01; v[8] = 0x40; v[9] = 0x40;
            v[10] = 0x02; // subcmd: request device info
            v
        }),
        // Joy-Con rumble only (ID=0x10)
        ("Joy-Con rumble (ID=0x10, 10 bytes)".into(), {
            let mut v = vec![0u8; 10];
            v[0] = 0x10;
            v
        }),
        // Try various sizes with ID=0x01
        ("ID=0x01, 10 bytes".into(), {
            let mut v = vec![0u8; 10];
            v[0] = 0x01;
            v
        }),
        ("ID=0x01, 16 bytes".into(), {
            let mut v = vec![0u8; 16];
            v[0] = 0x01;
            v
        }),
        ("ID=0x01, 64 bytes".into(), {
            let mut v = vec![0u8; 64];
            v[0] = 0x01;
            v
        }),
        // ID=0x05 (used by some Xbox controllers for special commands)
        ("ID=0x05, 13 bytes".into(), {
            let mut v = vec![0u8; 13];
            v[0] = 0x05;
            v
        }),
    ];

    for (desc, packet) in &test_packets {
        match device.write(packet) {
            Ok(n) => println!("  [OK ] {} -> wrote {} bytes", desc, n),
            Err(e) => println!("  [FAIL] {} -> {}", desc, e),
        }
        std::thread::sleep(Duration::from_millis(50));

        // Check for any response
        let mut buf = [0u8; 128];
        if let Ok(n) = device.read_timeout(&mut buf, 50) {
            if n > 0 {
                print!("    Response: {} bytes, ID=0x{:02X}: ", n, buf[0]);
                for b in &buf[..n.min(20)] {
                    print!("{:02X} ", b);
                }
                println!();
            }
        }
    }

    // Test 3: Try HidD_SetOutputReport directly (different code path)
    println!("\n--- Test 3: HidD_SetOutputReport ---");
    // hidapi write() already uses HidD_SetOutputReport on windows-native
    // but let's try with feature reports too
    let feature_packet = vec![0x02; 64]; // Try feature report
    match device.send_feature_report(&feature_packet) {
        Ok(()) => println!("  [OK] Feature report sent"),
        Err(e) => println!("  [FAIL] Feature report: {}", e),
    }

    // Test 4: Get feature report
    println!("\n--- Test 4: Get Feature Report ---");
    for report_id in [0x00u8, 0x01, 0x02, 0x03, 0x04, 0x05, 0x10, 0x20, 0x30] {
        let mut buf = [0u8; 128];
        buf[0] = report_id;
        match device.get_feature_report(&mut buf) {
            Ok(n) => {
                print!("  [OK] Feature ID 0x{:02X}: {} bytes = ", report_id, n);
                for b in &buf[..n.min(20)] {
                    print!("{:02X} ", b);
                }
                println!();
            }
            Err(_) => {} // silent for expected failures
        }
    }

    println!("\n=== Probe complete ===");
    std::thread::sleep(Duration::from_secs(2));
}
