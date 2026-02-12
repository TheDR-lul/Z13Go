//! Test XInput API to read Xbox/Legion controllers via windows crate.
//! Usage: cargo run --example xinput_test

use std::time::{Duration, Instant};
use windows::Win32::UI::Input::XboxController::*;

fn main() {
    println!("=== XInput Controller Test ===\n");
    println!("Scanning XInput slots 0-3...\n");

    let mut connected_slots: Vec<u32> = Vec::new();

    for i in 0..4u32 {
        let mut state = XINPUT_STATE::default();
        let result = unsafe { XInputGetState(i, &mut state) };
        if result == 0 {
            println!("  Slot {}: CONNECTED (packet #{})", i, state.dwPacketNumber);
            connected_slots.push(i);

            // Get capabilities
            let mut caps = XINPUT_CAPABILITIES::default();
            let cap_result = unsafe { XInputGetCapabilities(i, XINPUT_FLAG(0), &mut caps) };
            if cap_result == 0 {
                println!(
                    "    Type: {:?} SubType: {:?} Flags: {:?}",
                    caps.Type, caps.SubType, caps.Flags
                );
                println!(
                    "    Vibration: left_motor={} right_motor={}",
                    caps.Vibration.wLeftMotorSpeed, caps.Vibration.wRightMotorSpeed
                );
            }

            // Get battery info
            let mut battery = XINPUT_BATTERY_INFORMATION::default();
            let bat_result = unsafe {
                XInputGetBatteryInformation(i, BATTERY_DEVTYPE_GAMEPAD, &mut battery)
            };
            if bat_result == 0 {
                let btype = match battery.BatteryType.0 {
                    0x00 => "DISCONNECTED",
                    0x01 => "WIRED",
                    0x02 => "ALKALINE",
                    0x03 => "NIMH",
                    0xFF => "UNKNOWN",
                    _ => "OTHER",
                };
                let blevel = match battery.BatteryLevel.0 {
                    0x00 => "EMPTY",
                    0x01 => "LOW",
                    0x02 => "MEDIUM",
                    0x03 => "FULL",
                    _ => "?",
                };
                println!("    Battery: {} ({})", btype, blevel);
            }
        } else if result == 1167 {
            // ERROR_DEVICE_NOT_CONNECTED
            println!("  Slot {}: not connected", i);
        } else {
            println!("  Slot {}: error {}", i, result);
        }
    }

    if connected_slots.is_empty() {
        println!("\nNo XInput controllers connected!");
        return;
    }

    println!(
        "\nMonitoring {} controller(s) for 30 seconds...",
        connected_slots.len()
    );
    println!("Move sticks, press buttons to see data.\n");

    let start = Instant::now();
    let mut last_packets: Vec<u32> = vec![0; 4];
    let mut change_count = vec![0u64; 4];

    while start.elapsed() < Duration::from_secs(30) {
        for &slot in &connected_slots {
            let mut state = XINPUT_STATE::default();
            let result = unsafe { XInputGetState(slot, &mut state) };
            if result == 0 {
                if state.dwPacketNumber != last_packets[slot as usize] {
                    change_count[slot as usize] += 1;
                    let gp = &state.Gamepad;
                    let btns = decode_buttons(gp.wButtons.0);
                    println!(
                        "[{:>5.1}s] Slot {} pkt#{:<8} | LS:({:>6},{:>6}) RS:({:>6},{:>6}) LT:{:>3} RT:{:>3} | {}",
                        start.elapsed().as_secs_f64(),
                        slot,
                        state.dwPacketNumber,
                        gp.sThumbLX,
                        gp.sThumbLY,
                        gp.sThumbRX,
                        gp.sThumbRY,
                        gp.bLeftTrigger,
                        gp.bRightTrigger,
                        btns,
                    );
                    last_packets[slot as usize] = state.dwPacketNumber;
                }
            } else if result == 1167 {
                if last_packets[slot as usize] != 0 {
                    println!(
                        "[{:>5.1}s] Slot {} DISCONNECTED!",
                        start.elapsed().as_secs_f64(),
                        slot
                    );
                    last_packets[slot as usize] = 0;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }

    println!("\n=== Summary ===");
    for &slot in &connected_slots {
        println!(
            "  Slot {}: {} state changes in {:.1}s ({:.1}/sec)",
            slot,
            change_count[slot as usize],
            start.elapsed().as_secs_f64(),
            change_count[slot as usize] as f64 / start.elapsed().as_secs_f64()
        );
    }
}

fn decode_buttons(buttons: u16) -> String {
    let mut names = Vec::new();
    if buttons & 0x1000 != 0 { names.push("A"); }
    if buttons & 0x2000 != 0 { names.push("B"); }
    if buttons & 0x4000 != 0 { names.push("X"); }
    if buttons & 0x8000 != 0 { names.push("Y"); }
    if buttons & 0x0001 != 0 { names.push("DUp"); }
    if buttons & 0x0002 != 0 { names.push("DDown"); }
    if buttons & 0x0004 != 0 { names.push("DLeft"); }
    if buttons & 0x0008 != 0 { names.push("DRight"); }
    if buttons & 0x0010 != 0 { names.push("Start"); }
    if buttons & 0x0020 != 0 { names.push("Back"); }
    if buttons & 0x0040 != 0 { names.push("LThumb"); }
    if buttons & 0x0080 != 0 { names.push("RThumb"); }
    if buttons & 0x0100 != 0 { names.push("LB"); }
    if buttons & 0x0200 != 0 { names.push("RB"); }
    if names.is_empty() {
        String::new()
    } else {
        names.join("+")
    }
}
