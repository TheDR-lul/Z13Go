//! Full real-time monitor for both controllers.
//! Shows COMPLETE state of all 4 XInput slots every frame.
//! Highlights ANY change in bold.
//!
//! Usage: cargo run --example full_monitor
//!
//! Test procedure:
//! 1. Connect both controllers
//! 2. Press each physical button ONE AT A TIME
//! 3. Note which XInput value changes for each physical button
//!
//! Runs for 3 minutes with aggressive keep-alive (500ms).

use std::time::{Duration, Instant};
use windows::Win32::UI::Input::XboxController::*;

#[derive(Clone, Copy, Default, Debug)]
struct SlotState {
    connected: bool,
    buttons: u16,
    lx: i16,
    ly: i16,
    rx: i16,
    ry: i16,
    lt: u8,
    rt: u8,
    packet: u32,
}

fn send_keepalive(slot: u32) {
    let vib = XINPUT_VIBRATION { wLeftMotorSpeed: 1, wRightMotorSpeed: 0 };
    unsafe { XInputSetState(slot, &vib); }
    std::thread::sleep(Duration::from_millis(2));
    let vib_off = XINPUT_VIBRATION { wLeftMotorSpeed: 0, wRightMotorSpeed: 0 };
    unsafe { XInputSetState(slot, &vib_off); }
}

fn btn_names(bits: u16) -> String {
    let mut names = Vec::new();
    if bits & 0x0001 != 0 { names.push("DPadUp"); }
    if bits & 0x0002 != 0 { names.push("DPadDn"); }
    if bits & 0x0004 != 0 { names.push("DPadLt"); }
    if bits & 0x0008 != 0 { names.push("DPadRt"); }
    if bits & 0x0010 != 0 { names.push("Start"); }
    if bits & 0x0020 != 0 { names.push("Back"); }
    if bits & 0x0040 != 0 { names.push("LS"); }
    if bits & 0x0080 != 0 { names.push("RS"); }
    if bits & 0x0100 != 0 { names.push("LB"); }
    if bits & 0x0200 != 0 { names.push("RB"); }
    if bits & 0x0400 != 0 { names.push("Guide"); }
    if bits & 0x0800 != 0 { names.push("?0x800"); }
    if bits & 0x1000 != 0 { names.push("A"); }
    if bits & 0x2000 != 0 { names.push("B"); }
    if bits & 0x4000 != 0 { names.push("X"); }
    if bits & 0x8000 != 0 { names.push("Y"); }
    if names.is_empty() { "-".to_string() } else { names.join("+") }
}

fn main() {
    println!("=== Full XInput Real-Time Monitor ===");
    println!("Duration: 3 minutes. Keep-alive every 500ms.");
    println!("Press buttons ONE AT A TIME. Changes are logged below.\n");

    let start = Instant::now();
    let mut last_keepalive = Instant::now();
    let mut prev = [SlotState::default(); 4];
    let mut first = true;

    // Immediate keep-alive
    for i in 0..4u32 {
        send_keepalive(i);
    }

    while start.elapsed() < Duration::from_secs(180) {
        // Keep-alive every 500ms
        if last_keepalive.elapsed() > Duration::from_millis(500) {
            for i in 0..4u32 {
                let mut st = XINPUT_STATE::default();
                if unsafe { XInputGetState(i, &mut st) } == 0 {
                    send_keepalive(i);
                }
            }
            last_keepalive = Instant::now();
        }

        for slot in 0..4u32 {
            let idx = slot as usize;
            let mut state = XINPUT_STATE::default();
            let result = unsafe { XInputGetState(slot, &mut state) };

            let cur = if result == 0 {
                SlotState {
                    connected: true,
                    buttons: state.Gamepad.wButtons.0,
                    lx: state.Gamepad.sThumbLX,
                    ly: state.Gamepad.sThumbLY,
                    rx: state.Gamepad.sThumbRX,
                    ry: state.Gamepad.sThumbRY,
                    lt: state.Gamepad.bLeftTrigger,
                    rt: state.Gamepad.bRightTrigger,
                    packet: state.dwPacketNumber,
                }
            } else {
                SlotState { connected: false, ..Default::default() }
            };

            let p = &prev[idx];
            let t = start.elapsed().as_secs_f64();

            // Connection state change
            if cur.connected != p.connected {
                if cur.connected {
                    println!("[{:>6.1}s] SLOT {} >>> CONNECTED <<<", t, slot);
                    send_keepalive(slot);
                } else {
                    println!("[{:>6.1}s] SLOT {} >>> DISCONNECTED <<<", t, slot);
                }
                prev[idx] = cur;
                continue;
            }

            if !cur.connected {
                prev[idx] = cur;
                continue;
            }

            // First time init
            if first && slot == 0 {
                first = false;
                prev[idx] = cur;
                continue;
            }

            if p.packet == 0 && cur.packet > 0 {
                // first read after connect
                prev[idx] = cur;
                continue;
            }

            // Detect changes
            let btn_changed = cur.buttons ^ p.buttons;
            let lx_delta = (cur.lx as i32 - p.lx as i32).abs();
            let ly_delta = (cur.ly as i32 - p.ly as i32).abs();
            let rx_delta = (cur.rx as i32 - p.rx as i32).abs();
            let ry_delta = (cur.ry as i32 - p.ry as i32).abs();
            let lt_delta = (cur.lt as i32 - p.lt as i32).abs();
            let rt_delta = (cur.rt as i32 - p.rt as i32).abs();

            let has_change = btn_changed != 0 
                || lx_delta > 2000 || ly_delta > 2000 
                || rx_delta > 2000 || ry_delta > 2000
                || lt_delta > 5 || rt_delta > 5;

            if has_change {
                let mut changes = Vec::new();

                if btn_changed != 0 {
                    let pressed = cur.buttons & btn_changed;
                    let released = p.buttons & btn_changed;
                    if pressed != 0 {
                        changes.push(format!("BTN_ON: {} (0x{:04X})", btn_names(pressed), pressed));
                    }
                    if released != 0 {
                        changes.push(format!("BTN_OFF: {} (0x{:04X})", btn_names(released), released));
                    }
                }

                if lx_delta > 2000 || ly_delta > 2000 {
                    changes.push(format!("LStick: X={:>6} Y={:>6}", cur.lx, cur.ly));
                }
                if rx_delta > 2000 || ry_delta > 2000 {
                    changes.push(format!("RStick: X={:>6} Y={:>6}", cur.rx, cur.ry));
                }
                if lt_delta > 5 {
                    changes.push(format!("LT={:>3}", cur.lt));
                }
                if rt_delta > 5 {
                    changes.push(format!("RT={:>3}", cur.rt));
                }

                println!("[{:>6.1}s] Slot {} | {}", t, slot, changes.join(" | "));
                prev[idx] = cur;
            }
        }

        std::thread::sleep(Duration::from_millis(2));
    }

    println!("\nDone (3 min elapsed).");
}
