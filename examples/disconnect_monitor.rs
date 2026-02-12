//! Monitor BT disconnect patterns for Legion Go 2 controllers.
//! Tracks exact timing and correlation between controllers.
//!
//! Key question: does the left controller disconnect BECAUSE of the right
//! controller's activity, or is it an independent timeout?

use std::time::{Duration, Instant};
use windows::Win32::UI::Input::XboxController::*;

fn main() {
    println!("=== Disconnect Pattern Analyzer ===");
    println!("Monitors both controllers and correlates events.\n");

    // Init COM for WGI
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }

    let mut slots = [SlotState::default(); 4];
    let start = Instant::now();
    let mut last_status = Instant::now();
    let mut events: Vec<Event> = Vec::new();

    // NO keepalive - we want to observe natural behavior
    println!("[INFO] Keep-alive is DISABLED to observe natural disconnect timing.\n");

    loop {
        let t = start.elapsed().as_secs_f32();

        for i in 0..4u32 {
            let idx = i as usize;
            let mut state = XINPUT_STATE::default();
            let result = unsafe { XInputGetState(i, &mut state) };

            let now_connected = result == 0;
            let was_connected = slots[idx].connected;

            if now_connected && !was_connected {
                // CONNECT event
                let evt = Event {
                    time: t,
                    slot: i,
                    kind: EventKind::Connect,
                    detail: String::new(),
                };
                println!("[{:>8.2}s] SLOT {} CONNECTED", t, i);
                events.push(evt);
                slots[idx].connected = true;
                slots[idx].last_connect = t;
                slots[idx].last_activity = t;
                slots[idx].connect_count += 1;
            } else if !now_connected && was_connected {
                // DISCONNECT event
                let uptime = t - slots[idx].last_connect;
                let time_since_other_activity = slots.iter().enumerate()
                    .filter(|(j, _)| *j != idx)
                    .filter(|(_, s)| s.connected)
                    .map(|(_, s)| t - s.last_activity)
                    .min_by(|a, b| a.partial_cmp(b).unwrap())
                    .unwrap_or(999.0);

                let detail = format!(
                    "uptime={:.1}s, other_last_activity={:.1}s ago",
                    uptime, time_since_other_activity
                );
                println!(
                    "[{:>8.2}s] SLOT {} DISCONNECTED after {:.1}s (other activity {:.1}s ago)",
                    t, i, uptime, time_since_other_activity
                );

                let evt = Event {
                    time: t,
                    slot: i,
                    kind: EventKind::Disconnect,
                    detail,
                };
                events.push(evt);
                slots[idx].connected = false;
                slots[idx].disconnect_count += 1;
                slots[idx].last_disconnect = t;
            }

            if now_connected {
                let gp = &state.Gamepad;
                let has_input = gp.sThumbLX.abs() > 3000
                    || gp.sThumbLY.abs() > 3000
                    || gp.wButtons.0 != 0
                    || gp.bLeftTrigger > 10
                    || gp.bRightTrigger > 10;

                if has_input && !slots[idx].had_input {
                    println!(
                        "[{:>8.2}s] SLOT {} INPUT: btns=0x{:04X} LX={} LY={}",
                        t, i, gp.wButtons.0, gp.sThumbLX, gp.sThumbLY
                    );
                    slots[idx].last_activity = t;
                    slots[idx].input_count += 1;
                }
                slots[idx].had_input = has_input;

                // Track packet changes (any data update = BT traffic)
                if state.dwPacketNumber != slots[idx].last_packet {
                    slots[idx].last_packet = state.dwPacketNumber;
                    slots[idx].packet_count += 1;
                    slots[idx].last_bt_traffic = t;
                }
            }
        }

        // Also check WGI
        if let Ok(gamepads) = windows::Gaming::Input::Gamepad::Gamepads() {
            let count = gamepads.Size().unwrap_or(0);
            // Just track count changes
            static mut PREV_WGI: u32 = 99;
            unsafe {
                if count != PREV_WGI {
                    println!("[{:>8.2}s] WGI: {} gamepad(s)", t, count);
                    PREV_WGI = count;
                }
            }
        }

        // Status every 15s
        if last_status.elapsed() > Duration::from_secs(15) {
            println!("\n[{:>8.2}s] --- STATUS ---", t);
            for i in 0..4 {
                let s = &slots[i];
                if s.connect_count > 0 {
                    println!(
                        "  Slot {}: {} | connects={} disconnects={} | packets={} inputs={} | last_bt={:.1}s ago",
                        i,
                        if s.connected { "ON " } else { "OFF" },
                        s.connect_count, s.disconnect_count,
                        s.packet_count, s.input_count,
                        t - s.last_bt_traffic,
                    );
                }
            }

            // Analyze disconnect pattern
            let disconnects: Vec<&Event> = events.iter()
                .filter(|e| matches!(e.kind, EventKind::Disconnect))
                .collect();
            if disconnects.len() >= 2 {
                println!("  Disconnect pattern:");
                for evt in &disconnects {
                    println!("    t={:.1}s slot={} {}", evt.time, evt.slot, evt.detail);
                }
            }
            println!();
            last_status = Instant::now();
        }

        std::thread::sleep(Duration::from_millis(4));
    }
}

#[derive(Clone, Copy, Default)]
struct SlotState {
    connected: bool,
    last_connect: f32,
    last_disconnect: f32,
    last_activity: f32,
    last_bt_traffic: f32,
    last_packet: u32,
    had_input: bool,
    connect_count: u32,
    disconnect_count: u32,
    packet_count: u64,
    input_count: u64,
}

#[derive(Clone)]
struct Event {
    time: f32,
    slot: u32,
    kind: EventKind,
    detail: String,
}

#[derive(Clone)]
enum EventKind {
    Connect,
    Disconnect,
}
