//! Joy-Con mode switch utility for Legion Go 2 controllers.
//!
//! Attempts to communicate with the controllers using the Nintendo Joy-Con
//! HID protocol to switch them from "Simple HID mode" (0x3F) to
//! "Standard full mode" (0x30), which should enable analog triggers and IMU.
//!
//! Protocol reference: dekuNukem/Nintendo_Switch_Reverse_Engineering
//!
//! Usage: cargo run --release --example joycon_mode_switch

use std::time::Duration;

// Joy-Con output report: Rumble + Subcommand (report ID 0x01)
// Format: [0x01, counter, rumble(8), subcmd_id, subcmd_args...]
// Total: typically 49 bytes (0x31)

const REPORT_ID_RUMBLE_SUBCMD: u8 = 0x01;

// Neutral rumble data (8 bytes)
const NEUTRAL_RUMBLE: [u8; 8] = [0x00, 0x01, 0x40, 0x40, 0x00, 0x01, 0x40, 0x40];

// Subcommand IDs
const SUBCMD_REQUEST_DEVICE_INFO: u8 = 0x02;
const SUBCMD_SET_INPUT_REPORT_MODE: u8 = 0x03;
const SUBCMD_SET_PLAYER_LIGHTS: u8 = 0x30;
const SUBCMD_ENABLE_IMU: u8 = 0x40;
const SUBCMD_ENABLE_VIBRATION: u8 = 0x48;

// Input report modes
const INPUT_MODE_FULL: u8 = 0x30;     // Standard full mode @60Hz
const INPUT_MODE_SIMPLE: u8 = 0x3F;   // Simple HID mode (default for horizontal)

// Known VID/PIDs
const VID_MICROSOFT: u16 = 0x045E;
const PID_XINPUT_HID: u16 = 0x02E0;
const VID_NINTENDO: u16 = 0x057E;
const PID_JOYCON_L: u16 = 0x2006;
const PID_JOYCON_R: u16 = 0x2007;
const PID_PRO_CON: u16 = 0x2009;

fn main() {
    println!("=== Joy-Con Mode Switch for Legion Go 2 ===");
    println!("Attempting to communicate with controllers via HID protocol.\n");

    let api = match hidapi::HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            eprintln!("Failed to init hidapi: {}", e);
            return;
        }
    };

    // List ALL HID devices to find controllers
    println!("--- Scanning HID devices ---");
    let mut found_controllers = Vec::new();

    for dev in api.device_list() {
        let vid = dev.vendor_id();
        let pid = dev.product_id();
        let product = dev.product_string().unwrap_or("?");
        let path = dev.path().to_string_lossy();

        // Look for our controllers (045E:02E0) or real Joy-Cons
        let is_target = (vid == VID_MICROSOFT && pid == PID_XINPUT_HID)
            || (vid == VID_NINTENDO && (pid == PID_JOYCON_L || pid == PID_JOYCON_R || pid == PID_PRO_CON));

        if is_target {
            println!(
                "  [TARGET] VID:{:04X} PID:{:04X} '{}' usage_page:{:04X} usage:{:04X}",
                vid, pid, product,
                dev.usage_page(), dev.usage()
            );
            println!("    Path: {}", path);
            println!("    Interface: {}, Serial: {}",
                dev.interface_number(),
                dev.serial_number().unwrap_or("?")
            );
            found_controllers.push(dev.clone());
        }
    }

    if found_controllers.is_empty() {
        println!("\nNo target controllers found via hidapi.");
        println!("This might mean xinputhid.inf is blocking HID access.");
        println!("\nTrying to open by known BT HID path patterns...");

        // Try to enumerate ALL devices and show anything gamepad-related
        println!("\n--- All gamepad-like HID devices ---");
        for dev in api.device_list() {
            let up = dev.usage_page();
            let u = dev.usage();
            // Usage page 0x01 = Generic Desktop, Usage 0x04 = Joystick, 0x05 = Gamepad
            if up == 0x01 && (u == 0x04 || u == 0x05) {
                println!(
                    "  VID:{:04X} PID:{:04X} '{}' UP:{:04X} U:{:04X} IF:{} Path:{}",
                    dev.vendor_id(), dev.product_id(),
                    dev.product_string().unwrap_or("?"),
                    up, u, dev.interface_number(),
                    dev.path().to_string_lossy()
                );
                found_controllers.push(dev.clone());
            }
        }
    }

    if found_controllers.is_empty() {
        println!("\nStill no controllers found. Listing ALL HID devices:");
        for dev in api.device_list() {
            println!(
                "  VID:{:04X} PID:{:04X} '{}' UP:{:04X} U:{:04X} IF:{} S:'{}'",
                dev.vendor_id(), dev.product_id(),
                dev.product_string().unwrap_or("?"),
                dev.usage_page(), dev.usage(),
                dev.interface_number(),
                dev.serial_number().unwrap_or("?")
            );
        }
        return;
    }

    // Try to open each found controller
    println!("\n--- Attempting communication ---");
    let mut counter: u8 = 0;

    for (i, dev_info) in found_controllers.iter().enumerate() {
        println!("\nController #{}: VID:{:04X} PID:{:04X} '{}'",
            i, dev_info.vendor_id(), dev_info.product_id(),
            dev_info.product_string().unwrap_or("?"));

        let device = match dev_info.open_device(&api) {
            Ok(d) => {
                println!("  [OK] Device opened successfully!");
                d
            }
            Err(e) => {
                println!("  [FAIL] Cannot open: {}", e);
                println!("  (xinputhid.inf may be blocking access)");
                continue;
            }
        };

        // Set non-blocking mode for reads
        let _ = device.set_blocking_mode(false);

        // Step 1: Try to read current input report (see what mode we're in)
        println!("  Step 1: Reading current input...");
        let mut buf = [0u8; 64];
        match device.read_timeout(&mut buf, 100) {
            Ok(n) if n > 0 => {
                println!("  [OK] Got {} bytes. Report ID: 0x{:02X}", n, buf[0]);
                print!("  Data: ");
                for b in &buf[..n.min(20)] {
                    print!("{:02X} ", b);
                }
                println!("...");

                match buf[0] {
                    0x3F => println!("  -> Simple HID mode (0x3F) — default Joy-Con horizontal"),
                    0x30 => println!("  -> Standard full mode (0x30) — already in full mode!"),
                    0x21 => println!("  -> Standard input report with subcommand reply (0x21)"),
                    0x31 => println!("  -> NFC/IR mode (0x31)"),
                    _ => println!("  -> Unknown report type"),
                }
            }
            Ok(_) => println!("  No data available (non-blocking read returned 0)"),
            Err(e) => println!("  Read error: {}", e),
        }

        // Step 2: Send subcommand 0x02 — Request Device Info (safe, read-only)
        println!("  Step 2: Requesting device info (subcmd 0x02)...");
        let resp = send_subcmd(&device, &mut counter, SUBCMD_REQUEST_DEVICE_INFO, &[]);
        match resp {
            Ok(data) => {
                println!("  [OK] Got response! {} bytes", data.len());
                if data.len() >= 12 {
                    let fw_major = data[0];
                    let fw_minor = data[1];
                    let controller_type = data[2];
                    let type_str = match controller_type {
                        1 => "Left Joy-Con",
                        2 => "Right Joy-Con",
                        3 => "Pro Controller",
                        _ => "Unknown",
                    };
                    println!("  Firmware: {}.{}", fw_major, fw_minor);
                    println!("  Type: {} (0x{:02X})", type_str, controller_type);
                    print!("  MAC: ");
                    for b in &data[4..10] {
                        print!("{:02X}:", b);
                    }
                    println!();
                }
            }
            Err(e) => {
                println!("  [FAIL] No response: {}", e);
                println!("  Controller may not support Joy-Con protocol.");
                continue;
            }
        }

        // Step 3: Enable vibration (needed before other commands)
        println!("  Step 3: Enabling vibration (subcmd 0x48)...");
        match send_subcmd(&device, &mut counter, SUBCMD_ENABLE_VIBRATION, &[0x01]) {
            Ok(_) => println!("  [OK] Vibration enabled"),
            Err(e) => println!("  [WARN] {}", e),
        }

        // Step 4: Switch to Standard Full mode (0x30)
        println!("  Step 4: Switching to Standard Full mode (subcmd 0x03, arg 0x30)...");
        match send_subcmd(&device, &mut counter, SUBCMD_SET_INPUT_REPORT_MODE, &[INPUT_MODE_FULL]) {
            Ok(_) => println!("  [OK] Mode switch command sent!"),
            Err(e) => println!("  [FAIL] {}", e),
        }

        // Step 5: Enable IMU (6-axis sensor)
        println!("  Step 5: Enabling IMU (subcmd 0x40)...");
        match send_subcmd(&device, &mut counter, SUBCMD_ENABLE_IMU, &[0x01]) {
            Ok(_) => println!("  [OK] IMU enabled"),
            Err(e) => println!("  [WARN] {}", e),
        }

        // Step 6: Read input reports in new mode
        println!("  Step 6: Reading input reports in new mode...");
        std::thread::sleep(Duration::from_millis(100));

        for attempt in 0..20 {
            let mut buf = [0u8; 64];
            match device.read_timeout(&mut buf, 50) {
                Ok(n) if n > 0 => {
                    let report_id = buf[0];
                    println!(
                        "  [{}] Report 0x{:02X}, {} bytes: {}",
                        attempt, report_id, n,
                        buf[..n.min(30)].iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ")
                    );

                    if report_id == 0x30 || report_id == 0x31 {
                        println!("  *** FULL MODE ACTIVE! Controller switched successfully! ***");
                        // Parse standard full mode report
                        if n >= 13 {
                            let buttons1 = buf[3];
                            let buttons2 = buf[4];
                            let buttons3 = buf[5];
                            println!("  Buttons: {:02X} {:02X} {:02X}", buttons1, buttons2, buttons3);

                            // Stick data (12-bit per axis, packed)
                            if n >= 12 {
                                let ls_x = (buf[6] as u16) | ((buf[7] as u16 & 0x0F) << 8);
                                let ls_y = ((buf[7] as u16) >> 4) | ((buf[8] as u16) << 4);
                                let rs_x = (buf[9] as u16) | ((buf[10] as u16 & 0x0F) << 8);
                                let rs_y = ((buf[10] as u16) >> 4) | ((buf[11] as u16) << 4);
                                println!("  LS: ({}, {})  RS: ({}, {})", ls_x, ls_y, rs_x, rs_y);
                            }
                        }
                        break;
                    }
                }
                Ok(_) => {} // no data
                Err(e) => {
                    println!("  Read error: {}", e);
                    break;
                }
            }
        }

        // Set player lights to indicate success (visual feedback)
        println!("  Setting player light 1...");
        let _ = send_subcmd(&device, &mut counter, SUBCMD_SET_PLAYER_LIGHTS, &[0x01]);

        println!("  Done with controller #{}.", i);
    }

    println!("\n=== Complete ===");
    println!("If mode switch succeeded, XInput/WGI should now see full data.");
    println!("If it failed, xinputhid.inf is blocking HID access.");

    // Keep running to show output
    std::thread::sleep(Duration::from_secs(3));
}

/// Send a Joy-Con subcommand via output report 0x01 and wait for reply.
fn send_subcmd(
    device: &hidapi::HidDevice,
    counter: &mut u8,
    subcmd_id: u8,
    args: &[u8],
) -> Result<Vec<u8>, String> {
    // Build output report: [report_id, counter, rumble(8), subcmd, args...]
    let mut packet = vec![0u8; 49]; // Standard size for BT output
    packet[0] = REPORT_ID_RUMBLE_SUBCMD;
    packet[1] = *counter & 0x0F;
    *counter = counter.wrapping_add(1);

    // Neutral rumble
    packet[2..10].copy_from_slice(&NEUTRAL_RUMBLE);

    // Subcommand
    packet[10] = subcmd_id;

    // Arguments
    for (i, &b) in args.iter().enumerate() {
        if 11 + i < packet.len() {
            packet[11 + i] = b;
        }
    }

    // Send
    match device.write(&packet) {
        Ok(n) => {
            if n == 0 {
                return Err("Write returned 0 bytes".to_string());
            }
        }
        Err(e) => return Err(format!("Write failed: {}", e)),
    }

    // Wait for reply (input report 0x21 = subcommand reply)
    for _ in 0..15 {
        let mut buf = [0u8; 64];
        match device.read_timeout(&mut buf, 100) {
            Ok(n) if n > 0 => {
                // Report 0x21 = standard input with subcommand reply
                if buf[0] == 0x21 && n >= 15 {
                    let ack = buf[13];
                    let reply_subcmd = buf[14];
                    if reply_subcmd == subcmd_id {
                        // Extract reply data
                        let data = buf[15..n].to_vec();
                        return Ok(data);
                    }
                }
                // Also accept 0x30/0x31 as "mode changed" confirmation
                if buf[0] == 0x30 || buf[0] == 0x31 {
                    return Ok(buf[1..n].to_vec());
                }
            }
            Ok(_) => {} // timeout
            Err(e) => return Err(format!("Read error: {}", e)),
        }
    }

    Err("No reply received (timeout)".to_string())
}
