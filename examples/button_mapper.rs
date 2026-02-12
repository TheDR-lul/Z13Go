//! Automatic button/axis mapper for Legion Go 2 controllers.
//! Monitors XInput + WGI simultaneously and logs all changes.
//! 
//! Run with both controllers connected. Press each button/trigger/stick
//! one at a time to identify the mapping.
//!
//! Usage: cargo run --release --example button_mapper

use std::time::{Duration, Instant};
use windows::Win32::UI::Input::XboxController::*;

fn main() {
    println!("=== Legion Go 2 Button Mapper ===");
    println!("Monitors XInput (4 slots) + WGI simultaneously.");
    println!("Press buttons ONE AT A TIME on each controller.\n");

    // Init COM for WGI
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }

    // XInput state tracking
    let mut xi_prev = [XiState::default(); 4];
    let mut xi_connected = [false; 4];

    // WGI state tracking
    let mut wgi_prev: Vec<WgiState> = Vec::new();
    let mut wgi_count_prev = 0u32;

    let start = Instant::now();
    let mut last_status = Instant::now();

    println!("[{:>7.2}s] Starting... Connect both controllers.\n", 0.0);

    loop {
        let t = start.elapsed().as_secs_f32();

        // === XInput ===
        for slot in 0..4u32 {
            let idx = slot as usize;
            let mut state = XINPUT_STATE::default();
            let result = unsafe { XInputGetState(slot, &mut state) };

            if result == 0 {
                if !xi_connected[idx] {
                    println!("[{:>7.2}s] XInput slot {} CONNECTED", t, slot);
                    xi_connected[idx] = true;
                }

                let gp = &state.Gamepad;
                let cur = XiState {
                    lx: gp.sThumbLX,
                    ly: gp.sThumbLY,
                    rx: gp.sThumbRX,
                    ry: gp.sThumbRY,
                    lt: gp.bLeftTrigger,
                    rt: gp.bRightTrigger,
                    buttons: gp.wButtons.0,
                };

                let prev = &xi_prev[idx];

                // Detect button changes
                let btn_diff = cur.buttons ^ prev.buttons;
                if btn_diff != 0 {
                    let pressed = cur.buttons & btn_diff;
                    let released = prev.buttons & btn_diff;
                    if pressed != 0 {
                        println!(
                            "[{:>7.2}s] XI[{}] BTN PRESS   : 0x{:04X} = {}",
                            t, slot, pressed, decode_xi_buttons(pressed)
                        );
                    }
                    if released != 0 {
                        println!(
                            "[{:>7.2}s] XI[{}] BTN RELEASE : 0x{:04X} = {}",
                            t, slot, released, decode_xi_buttons(released)
                        );
                    }
                }

                // Detect stick changes (threshold 3000)
                if (cur.lx - prev.lx).abs() > 3000 || (cur.ly - prev.ly).abs() > 3000 {
                    println!(
                        "[{:>7.2}s] XI[{}] LEFT STICK  : X={:>6} Y={:>6}",
                        t, slot, cur.lx, cur.ly
                    );
                }
                if (cur.rx - prev.rx).abs() > 3000 || (cur.ry - prev.ry).abs() > 3000 {
                    println!(
                        "[{:>7.2}s] XI[{}] RIGHT STICK : X={:>6} Y={:>6}",
                        t, slot, cur.rx, cur.ry
                    );
                }

                // Detect trigger changes
                if (cur.lt as i16 - prev.lt as i16).abs() > 5 {
                    println!(
                        "[{:>7.2}s] XI[{}] LEFT TRIGGER: {}",
                        t, slot, cur.lt
                    );
                }
                if (cur.rt as i16 - prev.rt as i16).abs() > 5 {
                    println!(
                        "[{:>7.2}s] XI[{}] RIGHT TRIGGER: {}",
                        t, slot, cur.rt
                    );
                }

                xi_prev[idx] = cur;
            } else {
                if xi_connected[idx] {
                    println!("[{:>7.2}s] XInput slot {} DISCONNECTED", t, slot);
                    xi_connected[idx] = false;
                    xi_prev[idx] = XiState::default();
                }
            }
        }

        // === WGI ===
        if let Ok(gamepads) = windows::Gaming::Input::Gamepad::Gamepads() {
            let count = gamepads.Size().unwrap_or(0);
            if count != wgi_count_prev {
                println!("[{:>7.2}s] WGI: {} gamepad(s)", t, count);
                wgi_count_prev = count;
                wgi_prev.resize(count as usize, WgiState::default());
            }

            for i in 0..count {
                let idx = i as usize;
                if let Ok(gp) = gamepads.GetAt(i) {
                    if let Ok(r) = gp.GetCurrentReading() {
                        let cur = WgiState {
                            lx: r.LeftThumbstickX,
                            ly: r.LeftThumbstickY,
                            rx: r.RightThumbstickX,
                            ry: r.RightThumbstickY,
                            lt: r.LeftTrigger,
                            rt: r.RightTrigger,
                            buttons: r.Buttons.0,
                        };

                        if idx < wgi_prev.len() {
                            let prev = &wgi_prev[idx];

                            // Button changes
                            let btn_diff = cur.buttons ^ prev.buttons;
                            if btn_diff != 0 {
                                let pressed = cur.buttons & btn_diff;
                                let released = prev.buttons & btn_diff;
                                if pressed != 0 {
                                    println!(
                                        "[{:>7.2}s] WGI[{}] BTN PRESS   : 0x{:08X} = {}",
                                        t, i, pressed, decode_wgi_buttons(pressed)
                                    );
                                }
                                if released != 0 {
                                    println!(
                                        "[{:>7.2}s] WGI[{}] BTN RELEASE : 0x{:08X} = {}",
                                        t, i, released, decode_wgi_buttons(released)
                                    );
                                }
                            }

                            // Stick changes
                            if (cur.lx - prev.lx).abs() > 0.05 || (cur.ly - prev.ly).abs() > 0.05 {
                                println!(
                                    "[{:>7.2}s] WGI[{}] LEFT STICK  : X={:>7.3} Y={:>7.3}",
                                    t, i, cur.lx, cur.ly
                                );
                            }
                            if (cur.rx - prev.rx).abs() > 0.05 || (cur.ry - prev.ry).abs() > 0.05 {
                                println!(
                                    "[{:>7.2}s] WGI[{}] RIGHT STICK : X={:>7.3} Y={:>7.3}",
                                    t, i, cur.rx, cur.ry
                                );
                            }

                            // Trigger changes
                            if (cur.lt - prev.lt).abs() > 0.02 {
                                println!(
                                    "[{:>7.2}s] WGI[{}] LEFT TRIGGER : {:.3}",
                                    t, i, cur.lt
                                );
                            }
                            if (cur.rt - prev.rt).abs() > 0.02 {
                                println!(
                                    "[{:>7.2}s] WGI[{}] RIGHT TRIGGER: {:.3}",
                                    t, i, cur.rt
                                );
                            }

                            wgi_prev[idx] = cur;
                        }
                    }
                }
            }
        }

        // Also try RawGameController for extra buttons
        if let Ok(raws) = windows::Gaming::Input::RawGameController::RawGameControllers() {
            let count = raws.Size().unwrap_or(0);
            for i in 0..count {
                if let Ok(raw) = raws.GetAt(i) {
                    let na = raw.AxisCount().unwrap_or(0) as usize;
                    let nb = raw.ButtonCount().unwrap_or(0) as usize;
                    let ns = raw.SwitchCount().unwrap_or(0) as usize;
                    let mut axes = vec![0.0f64; na];
                    let mut btns = vec![false; nb];
                    let mut sws = vec![windows::Gaming::Input::GameControllerSwitchPosition::Center; ns];
                    let _ = raw.GetCurrentReading(&mut btns, &mut sws, &mut axes);

                    // Check for extra buttons beyond what Gamepad shows (buttons 14+)
                    for bi in 0..nb {
                        if btns[bi] {
                            // Only print rarely to avoid spam - just on first detection
                            // We'll print all pressed raw buttons in status
                            let _ = bi; // tracked via status
                        }
                    }
                }
            }
        }

        // Send keepalive
        for slot in 0..4u32 {
            if xi_connected[slot as usize] {
                let vib = XINPUT_VIBRATION { wLeftMotorSpeed: 2, wRightMotorSpeed: 2 };
                unsafe { XInputSetState(slot, &vib); }
                std::thread::sleep(Duration::from_millis(2));
                let off = XINPUT_VIBRATION { wLeftMotorSpeed: 0, wRightMotorSpeed: 0 };
                unsafe { XInputSetState(slot, &off); }
            }
        }

        std::thread::sleep(Duration::from_millis(4));

        // Status every 20s
        if last_status.elapsed() > Duration::from_secs(20) {
            let xi_count = xi_connected.iter().filter(|&&c| c).count();
            println!(
                "[{:>7.2}s] -- STATUS: XI={} connected, WGI={} --",
                t, xi_count, wgi_count_prev,
            );
            last_status = Instant::now();
        }
    }
}

#[derive(Clone, Copy, Default)]
struct XiState {
    lx: i16,
    ly: i16,
    rx: i16,
    ry: i16,
    lt: u8,
    rt: u8,
    buttons: u16,
}

#[derive(Clone, Copy, Default)]
struct WgiState {
    lx: f64,
    ly: f64,
    rx: f64,
    ry: f64,
    lt: f64,
    rt: f64,
    buttons: u32,
}

fn decode_xi_buttons(bits: u16) -> String {
    let mut names = Vec::new();
    if bits & 0x1000 != 0 { names.push("A"); }
    if bits & 0x2000 != 0 { names.push("B"); }
    if bits & 0x4000 != 0 { names.push("X"); }
    if bits & 0x8000 != 0 { names.push("Y"); }
    if bits & 0x0001 != 0 { names.push("DPadUp"); }
    if bits & 0x0002 != 0 { names.push("DPadDown"); }
    if bits & 0x0004 != 0 { names.push("DPadLeft"); }
    if bits & 0x0008 != 0 { names.push("DPadRight"); }
    if bits & 0x0010 != 0 { names.push("Start"); }
    if bits & 0x0020 != 0 { names.push("Back"); }
    if bits & 0x0040 != 0 { names.push("LThumb"); }
    if bits & 0x0080 != 0 { names.push("RThumb"); }
    if bits & 0x0100 != 0 { names.push("LB"); }
    if bits & 0x0200 != 0 { names.push("RB"); }
    if bits & 0x0400 != 0 { names.push("?bit10"); }
    if bits & 0x0800 != 0 { names.push("?bit11"); }
    if names.is_empty() { "(none)".to_string() } else { names.join("+") }
}

fn decode_wgi_buttons(bits: u32) -> String {
    let mut names = Vec::new();
    if bits & 0x01 != 0 { names.push("Menu"); }
    if bits & 0x02 != 0 { names.push("View"); }
    if bits & 0x04 != 0 { names.push("A"); }
    if bits & 0x08 != 0 { names.push("B"); }
    if bits & 0x10 != 0 { names.push("X"); }
    if bits & 0x20 != 0 { names.push("Y"); }
    if bits & 0x40 != 0 { names.push("DPadUp"); }
    if bits & 0x80 != 0 { names.push("DPadDown"); }
    if bits & 0x100 != 0 { names.push("DPadLeft"); }
    if bits & 0x200 != 0 { names.push("DPadRight"); }
    if bits & 0x400 != 0 { names.push("LShoulder"); }
    if bits & 0x800 != 0 { names.push("RShoulder"); }
    if bits & 0x1000 != 0 { names.push("LThumb"); }
    if bits & 0x2000 != 0 { names.push("RThumb"); }
    if bits & 0x4000 != 0 { names.push("Paddle1"); }
    if bits & 0x8000 != 0 { names.push("Paddle2"); }
    if bits & 0x10000 != 0 { names.push("Paddle3"); }
    if bits & 0x20000 != 0 { names.push("Paddle4"); }
    if names.is_empty() { "(none)".to_string() } else { names.join("+") }
}
