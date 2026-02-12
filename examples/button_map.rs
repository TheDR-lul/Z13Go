//! Detailed button/axis mapper for Legion Go controllers.
//! Shows EXACTLY which XInput bits change when you press each button.
//! Usage: cargo run --example button_map
//!
//! Press buttons ONE AT A TIME. The tool shows which bits changed.

use std::time::{Duration, Instant};
use windows::Win32::UI::Input::XboxController::*;

fn send_keepalive(slot: u32) {
    let vib = XINPUT_VIBRATION { wLeftMotorSpeed: 1, wRightMotorSpeed: 0 };
    unsafe { XInputSetState(slot, &vib); }
    std::thread::sleep(Duration::from_millis(2));
    let vib_off = XINPUT_VIBRATION { wLeftMotorSpeed: 0, wRightMotorSpeed: 0 };
    unsafe { XInputSetState(slot, &vib_off); }
}

fn main() {
    println!("=== Legion Go Button Mapper ===");
    println!("Press buttons ONE AT A TIME on each controller.");
    println!("Shows exactly which XInput bits/axes respond.");
    println!("Duration: 120 seconds. Press Ctrl+C to stop.\n");

    // Initial scan + immediate keep-alive
    let mut connected = Vec::new();
    for i in 0..4u32 {
        let mut state = XINPUT_STATE::default();
        if unsafe { XInputGetState(i, &mut state) } == 0 {
            println!("Slot {} CONNECTED", i);
            connected.push(i);
            send_keepalive(i);
        }
    }
    if connected.is_empty() {
        println!("No controllers connected!");
        return;
    }
    println!("\n--- Waiting for button presses... ---\n");

    let start = Instant::now();
    let mut last_keepalive = Instant::now();
    let mut prev_buttons = [0u16; 4];
    let mut prev_lx = [0i16; 4];
    let mut prev_ly = [0i16; 4];
    let mut prev_rx = [0i16; 4];
    let mut prev_ry = [0i16; 4];
    let mut prev_lt = [0u8; 4];
    let mut prev_rt = [0u8; 4];
    let mut initialized = [false; 4];

    while start.elapsed() < Duration::from_secs(120) {
        // Keep-alive every 500ms for ALL slots
        if last_keepalive.elapsed() > Duration::from_millis(500) {
            for i in 0..4u32 {
                let mut st = XINPUT_STATE::default();
                if unsafe { XInputGetState(i, &mut st) } == 0 {
                    send_keepalive(i);
                    if !connected.contains(&i) {
                        println!(
                            "[{:>5.1}s] Slot {} RECONNECTED",
                            start.elapsed().as_secs_f64(), i
                        );
                        connected.push(i);
                        initialized[i as usize] = false;
                    }
                }
            }
            last_keepalive = Instant::now();
        }

        for &slot in &connected {
            let idx = slot as usize;
            let mut state = XINPUT_STATE::default();
            if unsafe { XInputGetState(slot, &mut state) } != 0 {
                if initialized[idx] {
                    println!(
                        "[{:>5.1}s] Slot {} DISCONNECTED",
                        start.elapsed().as_secs_f64(), slot
                    );
                    initialized[idx] = false;
                }
                continue;
            }

            let gp = &state.Gamepad;
            let btns = gp.wButtons.0;
            let lx = gp.sThumbLX;
            let ly = gp.sThumbLY;
            let rx = gp.sThumbRX;
            let ry = gp.sThumbRY;
            let lt = gp.bLeftTrigger;
            let rt = gp.bRightTrigger;

            if !initialized[idx] {
                prev_buttons[idx] = btns;
                prev_lx[idx] = lx;
                prev_ly[idx] = ly;
                prev_rx[idx] = rx;
                prev_ry[idx] = ry;
                prev_lt[idx] = lt;
                prev_rt[idx] = rt;
                initialized[idx] = true;
                continue;
            }

            // Detect button changes
            let btn_changed = btns ^ prev_buttons[idx];
            if btn_changed != 0 {
                let pressed = btns & btn_changed;
                let released = prev_buttons[idx] & btn_changed;

                if pressed != 0 {
                    let names = decode_bits(pressed);
                    println!(
                        "[{:>5.1}s] Slot {} PRESSED:  bits=0x{:04X} -> {}",
                        start.elapsed().as_secs_f64(), slot, pressed, names
                    );
                }
                if released != 0 {
                    let names = decode_bits(released);
                    println!(
                        "[{:>5.1}s] Slot {} RELEASED: bits=0x{:04X} -> {}",
                        start.elapsed().as_secs_f64(), slot, released, names
                    );
                }
                prev_buttons[idx] = btns;
            }

            // Detect axis changes (threshold > 3000 to avoid noise)
            let lx_delta = (lx as i32 - prev_lx[idx] as i32).abs();
            let ly_delta = (ly as i32 - prev_ly[idx] as i32).abs();
            let rx_delta = (rx as i32 - prev_rx[idx] as i32).abs();
            let ry_delta = (ry as i32 - prev_ry[idx] as i32).abs();

            if lx_delta > 3000 || ly_delta > 3000 {
                println!(
                    "[{:>5.1}s] Slot {} LEFT STICK:  X={:>6} Y={:>6} (delta X:{:>5} Y:{:>5})",
                    start.elapsed().as_secs_f64(), slot, lx, ly, lx_delta, ly_delta
                );
                prev_lx[idx] = lx;
                prev_ly[idx] = ly;
            }
            if rx_delta > 3000 || ry_delta > 3000 {
                println!(
                    "[{:>5.1}s] Slot {} RIGHT STICK: X={:>6} Y={:>6} (delta X:{:>5} Y:{:>5})",
                    start.elapsed().as_secs_f64(), slot, rx, ry, rx_delta, ry_delta
                );
                prev_rx[idx] = rx;
                prev_ry[idx] = ry;
            }

            // Detect trigger changes
            let lt_delta = (lt as i32 - prev_lt[idx] as i32).abs();
            let rt_delta = (rt as i32 - prev_rt[idx] as i32).abs();
            if lt_delta > 10 {
                println!(
                    "[{:>5.1}s] Slot {} LEFT TRIGGER:  {} (delta {})",
                    start.elapsed().as_secs_f64(), slot, lt, lt_delta
                );
                prev_lt[idx] = lt;
            }
            if rt_delta > 10 {
                println!(
                    "[{:>5.1}s] Slot {} RIGHT TRIGGER: {} (delta {})",
                    start.elapsed().as_secs_f64(), slot, rt, rt_delta
                );
                prev_rt[idx] = rt;
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    println!("\nDone.");
}

fn decode_bits(bits: u16) -> String {
    let mut names = Vec::new();
    if bits & 0x0001 != 0 { names.push("DPad_Up"); }
    if bits & 0x0002 != 0 { names.push("DPad_Down"); }
    if bits & 0x0004 != 0 { names.push("DPad_Left"); }
    if bits & 0x0008 != 0 { names.push("DPad_Right"); }
    if bits & 0x0010 != 0 { names.push("Start"); }
    if bits & 0x0020 != 0 { names.push("Back"); }
    if bits & 0x0040 != 0 { names.push("LThumb"); }
    if bits & 0x0080 != 0 { names.push("RThumb"); }
    if bits & 0x0100 != 0 { names.push("LB"); }
    if bits & 0x0200 != 0 { names.push("RB"); }
    if bits & 0x0400 != 0 { names.push("Guide"); }
    if bits & 0x0800 != 0 { names.push("unknown_0x0800"); }
    if bits & 0x1000 != 0 { names.push("A"); }
    if bits & 0x2000 != 0 { names.push("B"); }
    if bits & 0x4000 != 0 { names.push("X"); }
    if bits & 0x8000 != 0 { names.push("Y"); }
    names.join(", ")
}
