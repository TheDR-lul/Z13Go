//! Full Joy-Con protocol test after driver swap.
//!
//! After running swap_to_hid.ps1, the controller should be accessible
//! as a standard HID device. This program:
//!   1. Opens the controller via hidapi
//!   2. Sends Joy-Con "Request Device Info" command
//!   3. Switches to "Standard Full" input mode (0x30)
//!   4. Reads all input data: buttons, sticks, triggers, IMU (gyro/accel)
//!
//! Run with: cargo run --example joycon_full_test --release

use std::time::{Duration, Instant};
use std::io::Write;

const VID: u16 = 0x045E;
const PID: u16 = 0x02E0;

// Joy-Con report IDs
const OUTPUT_RUMBLE_SUBCMD: u8 = 0x01;

// Joy-Con subcommands
const SUBCMD_REQUEST_DEVICE_INFO: u8 = 0x02;
const SUBCMD_SET_INPUT_REPORT_MODE: u8 = 0x03;
const SUBCMD_SET_PLAYER_LIGHTS: u8 = 0x30;
const SUBCMD_ENABLE_IMU: u8 = 0x40;
const SUBCMD_ENABLE_VIBRATION: u8 = 0x48;

// Input report modes
const INPUT_MODE_STANDARD_FULL: u8 = 0x30; // 6-axis + buttons + analog sticks

fn main() {
    println!("=== Joy-Con Full Protocol Test ===");
    println!("Make sure you've run swap_to_hid.ps1 first!\n");

    let api = hidapi::HidApi::new().expect("Failed to init hidapi");

    // Find all controllers
    let devices: Vec<_> = api.device_list()
        .filter(|d| d.vendor_id() == VID && d.product_id() == PID)
        .collect();

    println!("Found {} HID device(s) for VID:{:04X} PID:{:04X}", devices.len(), VID, PID);

    if devices.is_empty() {
        println!("\nNo controllers found!");
        println!("Possible reasons:");
        println!("  1. swap_to_hid.ps1 was not run (xinputhid still active)");
        println!("  2. Controller is not connected");
        println!("  3. Controller hasn't reconnected after driver swap");
        println!("\nTry pressing a button on the controller to wake it up.");
        wait_exit();
        return;
    }

    for (i, dev_info) in devices.iter().enumerate() {
        let serial = dev_info.serial_number().unwrap_or("?");
        println!("\n[{}] Serial:{} UsagePage:0x{:04X} Usage:0x{:04X}",
            i, serial, dev_info.usage_page(), dev_info.usage());

        let device = match dev_info.open_device(&api) {
            Ok(d) => {
                println!("  [OK] Opened");
                d
            }
            Err(e) => {
                println!("  [FAIL] Open: {}", e);
                continue;
            }
        };

        // First, try reading to see if we already get data
        println!("\n--- Phase 1: Read test (before any commands) ---");
        let _ = device.set_blocking_mode(false);
        let mut buf = [0u8; 362];
        let mut got_data = false;

        for _ in 0..20 {
            match device.read_timeout(&mut buf, 50) {
                Ok(0) => {}
                Ok(n) => {
                    println!("  Got report: {} bytes, ID=0x{:02X}", n, buf[0]);
                    print_hex(&buf[..n.min(48)]);
                    got_data = true;
                    break;
                }
                Err(e) => {
                    println!("  Read error: {}", e);
                    break;
                }
            }
        }

        if !got_data {
            println!("  No data received (device might still be blocked by xinputhid)");
        }

        // Phase 2: Send Joy-Con commands
        println!("\n--- Phase 2: Joy-Con Protocol Commands ---");

        // Command counter for Joy-Con protocol
        let mut cmd_counter: u8 = 0;

        // 2a. Request Device Info
        println!("  Sending: Request Device Info (subcmd 0x02)...");
        match send_subcmd(&device, &mut cmd_counter, SUBCMD_REQUEST_DEVICE_INFO, &[]) {
            Ok(()) => {
                // Read response
                match read_response(&device, 2000) {
                    Some(data) => {
                        println!("  Response: {} bytes", data.len());
                        print_hex(&data[..data.len().min(48)]);
                        parse_device_info(&data);
                    }
                    None => println!("  No response"),
                }
            }
            Err(e) => println!("  Send failed: {}", e),
        }

        // 2b. Enable vibration
        println!("\n  Sending: Enable Vibration (subcmd 0x48)...");
        match send_subcmd(&device, &mut cmd_counter, SUBCMD_ENABLE_VIBRATION, &[0x01]) {
            Ok(()) => { let _ = read_response(&device, 500); println!("  OK"); }
            Err(e) => println!("  Failed: {}", e),
        }

        // 2c. Enable IMU (6-axis sensor)
        println!("  Sending: Enable IMU (subcmd 0x40)...");
        match send_subcmd(&device, &mut cmd_counter, SUBCMD_ENABLE_IMU, &[0x01]) {
            Ok(()) => { let _ = read_response(&device, 500); println!("  OK"); }
            Err(e) => println!("  Failed: {}", e),
        }

        // 2d. Set input report mode to Standard Full (0x30)
        println!("  Sending: Set Input Report Mode = 0x30 (Standard Full)...");
        match send_subcmd(&device, &mut cmd_counter, SUBCMD_SET_INPUT_REPORT_MODE, &[INPUT_MODE_STANDARD_FULL]) {
            Ok(()) => {
                match read_response(&device, 1000) {
                    Some(data) => {
                        println!("  Response: {} bytes, ID=0x{:02X}", data.len(), data[0]);
                        if data[0] == 0x21 || data[0] == 0x30 {
                            println!("  [SUCCESS] Controller switched to Standard Full mode!");
                        }
                    }
                    None => println!("  No response (might still have switched)"),
                }
            }
            Err(e) => println!("  Failed: {}", e),
        }

        // 2e. Set player lights (just LED 1 to confirm communication)
        println!("  Sending: Set Player Light 1...");
        match send_subcmd(&device, &mut cmd_counter, SUBCMD_SET_PLAYER_LIGHTS, &[0x01]) {
            Ok(()) => { let _ = read_response(&device, 500); println!("  OK"); }
            Err(e) => println!("  Failed: {}", e),
        }

        // Phase 3: Read input reports continuously
        println!("\n--- Phase 3: Live Input (20 seconds) ---");
        println!("Press buttons, move sticks, triggers, paddles!");
        println!("Changed bytes highlighted in yellow.\n");

        let _ = device.set_blocking_mode(false);
        let start = Instant::now();
        let mut prev_data: Vec<u8> = Vec::new();
        let mut total = 0u32;
        let mut changed = 0u32;

        while start.elapsed() < Duration::from_secs(20) {
            match device.read_timeout(&mut buf, 50) {
                Ok(0) => continue,
                Ok(n) => {
                    total += 1;
                    let data = buf[..n].to_vec();

                    if data != prev_data {
                        changed += 1;
                        let elapsed = start.elapsed().as_secs_f32();

                        // Don't spam - only show every 200ms or when buttons change
                        let buttons_changed = if prev_data.len() >= 6 && data.len() >= 6 {
                            data[1..6] != prev_data[1..6]
                        } else {
                            true
                        };

                        if buttons_changed || changed <= 10 || changed % 50 == 0 {
                            print!("[{:>6.1}s] ", elapsed);

                            // Show bytes with highlighting
                            for (j, &b) in data.iter().enumerate() {
                                if j >= 24 { print!("..."); break; }
                                let diff = prev_data.get(j).map_or(true, |&p| p != b);
                                if diff && !prev_data.is_empty() {
                                    print!("\x1b[1;33m{:02X}\x1b[0m ", b);
                                } else {
                                    print!("{:02X} ", b);
                                }
                            }
                            println!();

                            // Parse full report
                            if data[0] == 0x30 || data[0] == 0x21 {
                                parse_full_report(&data);
                            } else if data[0] == 0x3F {
                                parse_simple_report(&data);
                            }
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

        println!("\nTotal reports: {}, Changed: {}", total, changed);
    }

    println!("\n=== Test Complete ===");
    wait_exit();
}

fn send_subcmd(device: &hidapi::HidDevice, counter: &mut u8, subcmd: u8, params: &[u8]) -> Result<(), String> {
    let mut buf = [0u8; 49];
    buf[0] = OUTPUT_RUMBLE_SUBCMD; // Report ID
    buf[1] = *counter;
    *counter = counter.wrapping_add(1) & 0x0F;

    // Neutral rumble data (bytes 2-9)
    buf[2] = 0x00; buf[3] = 0x01; buf[4] = 0x40; buf[5] = 0x40;
    buf[6] = 0x00; buf[7] = 0x01; buf[8] = 0x40; buf[9] = 0x40;

    // Subcommand
    buf[10] = subcmd;

    // Parameters
    for (i, &p) in params.iter().enumerate() {
        if 11 + i < buf.len() {
            buf[11 + i] = p;
        }
    }

    match device.write(&buf) {
        Ok(n) => {
            println!("    Wrote {} bytes", n);
            Ok(())
        }
        Err(e) => Err(format!("{}", e)),
    }
}

fn read_response(device: &hidapi::HidDevice, timeout_ms: u32) -> Option<Vec<u8>> {
    let mut buf = [0u8; 362];
    let start = Instant::now();
    let timeout = Duration::from_millis(timeout_ms as u64);

    while start.elapsed() < timeout {
        match device.read_timeout(&mut buf, 100) {
            Ok(0) => continue,
            Ok(n) => return Some(buf[..n].to_vec()),
            Err(_) => return None,
        }
    }
    None
}

fn parse_device_info(data: &[u8]) {
    if data.len() < 16 || data[0] != 0x21 { return; }

    // Subcmd reply is at byte 13+
    if data.len() >= 27 && data[14] == 0x02 {
        let fw_major = data[15];
        let fw_minor = data[16];
        let dev_type = data[17]; // 1=Left Joy-Con, 2=Right Joy-Con, 3=Pro Controller
        let mac = &data[19..25];

        let type_name = match dev_type {
            1 => "Left Joy-Con",
            2 => "Right Joy-Con",
            3 => "Pro Controller",
            _ => "Unknown",
        };

        println!("    Device: {} (type={})", type_name, dev_type);
        println!("    Firmware: {}.{}", fw_major, fw_minor);
        println!("    MAC: {:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]);
    }
}

fn parse_full_report(data: &[u8]) {
    if data.len() < 13 { return; }

    let _timer = data[1];
    let battery = (data[2] >> 4) & 0x0F;
    let charging = data[2] & 0x10 != 0;

    // Buttons - 3 bytes
    let btn_right = data[3]; // Y X B A SR SL R ZR
    let btn_shared = data[4]; // Minus Plus RStick LStick Home Capture
    let btn_left = data[5]; // Down Up Right Left SR SL L ZL

    // Right controller buttons
    let mut btns = Vec::new();
    if btn_right & 0x01 != 0 { btns.push("Y"); }
    if btn_right & 0x02 != 0 { btns.push("X"); }
    if btn_right & 0x04 != 0 { btns.push("B"); }
    if btn_right & 0x08 != 0 { btns.push("A"); }
    if btn_right & 0x10 != 0 { btns.push("SR"); }
    if btn_right & 0x20 != 0 { btns.push("SL"); }
    if btn_right & 0x40 != 0 { btns.push("R"); }    // RB
    if btn_right & 0x80 != 0 { btns.push("ZR"); }   // RT (trigger!)

    // Left controller buttons
    if btn_left & 0x01 != 0 { btns.push("Down"); }
    if btn_left & 0x02 != 0 { btns.push("Up"); }
    if btn_left & 0x04 != 0 { btns.push("Right"); }
    if btn_left & 0x08 != 0 { btns.push("Left"); }
    if btn_left & 0x10 != 0 { btns.push("SR_L"); }
    if btn_left & 0x20 != 0 { btns.push("SL_L"); }
    if btn_left & 0x40 != 0 { btns.push("L"); }    // LB
    if btn_left & 0x80 != 0 { btns.push("ZL"); }   // LT (trigger!)

    // Shared buttons
    if btn_shared & 0x01 != 0 { btns.push("Minus"); }
    if btn_shared & 0x02 != 0 { btns.push("Plus"); }
    if btn_shared & 0x04 != 0 { btns.push("RStick"); }
    if btn_shared & 0x08 != 0 { btns.push("LStick"); }
    if btn_shared & 0x10 != 0 { btns.push("Home"); }
    if btn_shared & 0x20 != 0 { btns.push("Capture"); }

    // Sticks - 12-bit packed values
    let lx = (data[6] as u16) | (((data[7] as u16) & 0x0F) << 8);
    let ly = (((data[7] as u16) >> 4) & 0x0F) | ((data[8] as u16) << 4);
    let rx = (data[9] as u16) | (((data[10] as u16) & 0x0F) << 8);
    let ry = (((data[10] as u16) >> 4) & 0x0F) | ((data[11] as u16) << 4);

    let btn_str = if btns.is_empty() { "(none)".to_string() } else { btns.join("+") };
    print!("    Bat:{}{}  Stk:L({:>4},{:>4}) R({:>4},{:>4})  Btn: {}",
        battery, if charging { "+" } else { "" },
        lx, ly, rx, ry, btn_str);

    // IMU data if present
    if data.len() >= 49 {
        let accel_x = i16::from_le_bytes([data[13], data[14]]);
        let accel_y = i16::from_le_bytes([data[15], data[16]]);
        let accel_z = i16::from_le_bytes([data[17], data[18]]);
        let gyro_x = i16::from_le_bytes([data[19], data[20]]);
        let gyro_y = i16::from_le_bytes([data[21], data[22]]);
        let gyro_z = i16::from_le_bytes([data[23], data[24]]);
        print!("  IMU: a({:>6},{:>6},{:>6}) g({:>6},{:>6},{:>6})",
            accel_x, accel_y, accel_z, gyro_x, gyro_y, gyro_z);
    }
    println!();
}

fn parse_simple_report(data: &[u8]) {
    if data.len() < 12 { return; }

    let btn1 = data[1];
    let btn2 = data[2];
    let hat = data[3];

    let mut btns = Vec::new();
    // Right Joy-Con button byte
    if btn1 & 0x01 != 0 { btns.push("Y"); }
    if btn1 & 0x02 != 0 { btns.push("X"); }
    if btn1 & 0x04 != 0 { btns.push("B"); }
    if btn1 & 0x08 != 0 { btns.push("A"); }
    if btn1 & 0x10 != 0 { btns.push("SR"); }
    if btn1 & 0x20 != 0 { btns.push("SL"); }
    if btn1 & 0x40 != 0 { btns.push("R"); }
    if btn1 & 0x80 != 0 { btns.push("ZR"); }
    // Shared
    if btn2 & 0x01 != 0 { btns.push("Minus"); }
    if btn2 & 0x02 != 0 { btns.push("Plus"); }
    if btn2 & 0x04 != 0 { btns.push("RStick"); }
    if btn2 & 0x08 != 0 { btns.push("LStick"); }
    if btn2 & 0x10 != 0 { btns.push("Home"); }
    if btn2 & 0x20 != 0 { btns.push("Capture"); }

    let btn_str = if btns.is_empty() { "(none)".to_string() } else { btns.join("+") };
    let hat_dir = match hat {
        0 => "N", 1 => "NE", 2 => "E", 3 => "SE",
        4 => "S", 5 => "SW", 6 => "W", 7 => "NW",
        8 => "-", _ => "?",
    };

    println!("    [Simple 0x3F] Hat:{} Stk:({},{})({},{})  Btn: {}",
        hat_dir, data[4], data[5], data[6], data[7], btn_str);
}

fn print_hex(data: &[u8]) {
    print!("    ");
    for b in data {
        print!("{:02X} ", b);
    }
    println!();
}

fn wait_exit() {
    println!("\nPress Enter to exit...");
    let _ = std::io::stdout().flush();
    let mut buf = String::new();
    let _ = std::io::stdin().read_line(&mut buf);
}
