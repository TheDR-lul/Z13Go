//! XInput polling and state management.
//!
//! NOTE: Keep-alive (vibration pulses) was REMOVED because it CAUSED disconnects!
//! Sending XInputSetState to multiple BT controllers simultaneously overloads
//! the BT adapter, starving one connection and triggering supervision timeout.
//! Without keep-alive, both controllers stay connected indefinitely.

use super::state::{ControllerAssignment, SharedXInputState, XInputControllerState};
use parking_lot::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::XboxController::*;

/// Info about an XInput slot.
#[derive(Debug, Clone)]
pub struct XInputSlotInfo {
    pub slot: u32,
    pub connected: bool,
    pub dev_type: u8,
    pub dev_subtype: u8,
}

/// XInput reader that manages the polling thread for all 4 slots.
pub struct XInputReader {
    states: [SharedXInputState; 4],
    running: Arc<AtomicBool>,
    thread_handle: Option<std::thread::JoinHandle<()>>,
}

impl XInputReader {
    /// Create a new reader and start polling.
    pub fn new() -> Self {
        let states: [SharedXInputState; 4] = [
            Arc::new(RwLock::new(XInputControllerState::new(0))),
            Arc::new(RwLock::new(XInputControllerState::new(1))),
            Arc::new(RwLock::new(XInputControllerState::new(2))),
            Arc::new(RwLock::new(XInputControllerState::new(3))),
        ];
        let running = Arc::new(AtomicBool::new(true));

        let states_clone = states.clone();
        let running_clone = running.clone();

        let thread_handle = std::thread::Builder::new()
            .name("xinput-poller".into())
            .spawn(move || {
                poll_loop(states_clone, running_clone);
            })
            .expect("Failed to spawn XInput polling thread");

        Self {
            states,
            running,
            thread_handle: Some(thread_handle),
        }
    }

    /// Get shared state for a slot (0-3).
    pub fn state(&self, slot: usize) -> &SharedXInputState {
        &self.states[slot]
    }

    /// Get all 4 shared states.
    pub fn all_states(&self) -> &[SharedXInputState; 4] {
        &self.states
    }

    /// Stop the polling thread.
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(h) = self.thread_handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for XInputReader {
    fn drop(&mut self) {
        self.stop();
    }
}

fn decode_buttons(buttons: u16) -> Vec<&'static str> {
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
    names
}

fn normalize_stick(val: i16) -> f32 {
    if val >= 0 {
        val as f32 / 32767.0
    } else {
        val as f32 / 32768.0
    }
}

fn poll_loop(states: [SharedXInputState; 4], running: Arc<AtomicBool>) {
    let mut last_packets = [0u32; 4];
    let mut was_connected = [false; 4];

    // NO keep-alive! XInputSetState (vibration) to multiple BT controllers
    // simultaneously overloads the BT adapter and causes disconnects.
    // Controllers maintain their BT connection on their own.

    while running.load(Ordering::Relaxed) {
        let now = Instant::now();

        for i in 0..4u32 {
            let idx = i as usize;
            let mut xinput_state = XINPUT_STATE::default();
            let result = unsafe { XInputGetState(i, &mut xinput_state) };

            let mut state = states[idx].write();

            if result == 0 {
                // Connected
                if !was_connected[idx] {
                    tracing::info!("XInput slot {} connected", i);
                    was_connected[idx] = true;
                    // Auto-reassign from previous assignment (survives reconnects)
                    if state.assignment == ControllerAssignment::Unassigned
                        && state.prev_assignment != ControllerAssignment::Unassigned
                    {
                        tracing::info!(
                            "XInput slot {} auto-reassigned as {:?}",
                            i, state.prev_assignment
                        );
                        state.assignment = state.prev_assignment;
                    }
                }
                state.connected = true;

                if xinput_state.dwPacketNumber != last_packets[idx] {
                    let gp = &xinput_state.Gamepad;
                    state.left_stick_x = gp.sThumbLX;
                    state.left_stick_y = gp.sThumbLY;
                    state.right_stick_x = gp.sThumbRX;
                    state.right_stick_y = gp.sThumbRY;
                    state.left_trigger = gp.bLeftTrigger;
                    state.right_trigger = gp.bRightTrigger;
                    state.buttons = gp.wButtons.0;
                    state.pressed_buttons = decode_buttons(gp.wButtons.0);
                    state.packet_number = xinput_state.dwPacketNumber;
                    state.last_update = Some(now);
                    state.update_count += 1;

                    // Normalized values
                    state.left_stick_x_norm = normalize_stick(gp.sThumbLX);
                    state.left_stick_y_norm = normalize_stick(gp.sThumbLY);
                    state.right_stick_x_norm = normalize_stick(gp.sThumbRX);
                    state.right_stick_y_norm = normalize_stick(gp.sThumbRY);
                    state.left_trigger_norm = gp.bLeftTrigger as f32 / 255.0;
                    state.right_trigger_norm = gp.bRightTrigger as f32 / 255.0;

                    // Update detected capabilities
                    // (need a clone to avoid borrow issues)
                    let snapshot = state.clone();
                    state.detected.observe(&snapshot);

                    // Note: auto-detection by buttons is NOT possible for Legion Go 2.
                    // Both controllers remap their physical buttons to the same XInput layout.
                    // Assignment must be done manually by the user.

                    last_packets[idx] = xinput_state.dwPacketNumber;
                }
            } else {
                // Disconnected
                if was_connected[idx] {
                    tracing::warn!("XInput slot {} disconnected", i);
                    state.last_disconnect = Some(now);
                    state.disconnect_count += 1;
                    was_connected[idx] = false;
                    // Remember assignment for auto-reassign on reconnect
                    if state.assignment != ControllerAssignment::Unassigned {
                        state.prev_assignment = state.assignment;
                        tracing::info!(
                            "XInput slot {} remembering assignment {:?} for reconnect",
                            i, state.prev_assignment
                        );
                    }
                }
                state.connected = false;
                last_packets[idx] = 0;
            }
        }

        // Sleep ~8ms for ~125Hz polling.
        // Lower rate reduces BT adapter load and helps prevent disconnects.
        // 125Hz is still plenty for responsive input.
        std::thread::sleep(Duration::from_millis(8));
    }
}
