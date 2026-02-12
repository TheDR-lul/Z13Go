//! Joy-Con-style remapping for Legion Go 2 detached controllers.
//!
//! Problem: Each controller presents as a full Xbox gamepad but with:
//! - Stick rotated 90° (held sideways like a Switch Joy-Con)
//! - Physical D-pad on left controller → reported as ABXY
//! - Physical triggers → may report as digital buttons, not analog axes
//! - Both sticks → XInput Left Stick only (Right Stick axes unused)
//! - Back paddles → XInput trigger axes
//!
//! Solution: Remap raw XInput per controller before aggregation.

use crate::wgi::reader::WgiGamepadState;
use crate::xinput::state::XInputControllerState;

// ─── XInput button constants ───────────────────────────────────────
pub const BTN_DPAD_UP: u16 = 0x0001;
pub const BTN_DPAD_DOWN: u16 = 0x0002;
pub const BTN_DPAD_LEFT: u16 = 0x0004;
pub const BTN_DPAD_RIGHT: u16 = 0x0008;
pub const BTN_START: u16 = 0x0010;
pub const BTN_BACK: u16 = 0x0020;
pub const BTN_LTHUMB: u16 = 0x0040;
pub const BTN_RTHUMB: u16 = 0x0080;
pub const BTN_LB: u16 = 0x0100;
pub const BTN_RB: u16 = 0x0200;
pub const BTN_A: u16 = 0x1000;
pub const BTN_B: u16 = 0x2000;
pub const BTN_X: u16 = 0x4000;
pub const BTN_Y: u16 = 0x8000;

// ─── Stick rotation ────────────────────────────────────────────────

/// Rotation to apply to stick axes to compensate for sideways orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickRotation {
    /// No rotation (identity).
    None,
    /// 90° clockwise: new_x = old_y, new_y = -old_x
    Cw90,
    /// 90° counter-clockwise: new_x = -old_y, new_y = old_x
    Ccw90,
    /// 180° flip: new_x = -old_x, new_y = -old_y
    Rotate180,
}

impl StickRotation {
    pub const ALL: [StickRotation; 4] = [
        Self::None,
        Self::Cw90,
        Self::Ccw90,
        Self::Rotate180,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "None (0°)",
            Self::Cw90 => "CW 90°",
            Self::Ccw90 => "CCW 90°",
            Self::Rotate180 => "180°",
        }
    }

    pub fn index(&self) -> usize {
        match self {
            Self::None => 0,
            Self::Cw90 => 1,
            Self::Ccw90 => 2,
            Self::Rotate180 => 3,
        }
    }
}

fn negate_i16(v: i16) -> i16 {
    if v == i16::MIN {
        i16::MAX
    } else {
        -v
    }
}

fn rotate_stick(x: i16, y: i16, rotation: StickRotation) -> (i16, i16) {
    match rotation {
        StickRotation::None => (x, y),
        StickRotation::Cw90 => (y, negate_i16(x)),
        StickRotation::Ccw90 => (negate_i16(y), x),
        StickRotation::Rotate180 => (negate_i16(x), negate_i16(y)),
    }
}

// ─── Button remap entry ────────────────────────────────────────────

/// One remapping rule: if `input_mask` is set, produce `output_mask`.
#[derive(Debug, Clone, Copy)]
pub struct ButtonRule {
    pub input: u16,
    pub output: u16,
}

impl ButtonRule {
    pub const fn new(input: u16, output: u16) -> Self {
        Self { input, output }
    }
}

// ─── Remap profile ────────────────────────────────────────────────

/// Full remapping config for one controller side.
#[derive(Debug, Clone)]
pub struct RemapProfile {
    /// Rotation applied to the stick axes.
    pub stick_rotation: StickRotation,
    /// Which XInput stick to read (both controllers use Left Stick).
    pub use_left_stick: bool,
    /// Button remapping table: input bit → output bit.
    pub button_rules: Vec<ButtonRule>,
    /// If true, pass through analog trigger values as-is.
    pub pass_analog_triggers: bool,
    /// If true, XInput LB button press → treat as full analog left trigger (255).
    pub lb_to_left_trigger: bool,
    /// If true, XInput RB button press → treat as full analog right trigger (255).
    pub rb_to_right_trigger: bool,
}

impl RemapProfile {
    /// Default remap for the LEFT controller (Legion Go 2).
    ///
    /// CONFIRMED by hardware testing:
    /// - Physical stick Up → XInput LX:-32768 → stick is rotated 90° CW
    /// - Physical D-pad Up → XInput X (0x4000) → 90° CCW positional rotation
    /// - Physical LT trigger → NOT detected via XInput at all (no axis, no button)
    /// - Physical LB → XInput RB (remap to LB)
    /// - Physical View → XInput Back (pass through)
    /// - Physical L3 → XInput LThumb (pass through)
    ///
    /// D-pad → ABXY rotation (90° CCW of positions):
    ///   DUp (12h) → X (9h/left)    → confirmed
    ///   DRight (3h) → Y (12h/top)  → derived from rotation
    ///   DDown (6h) → B (3h/right)  → derived from rotation
    ///   DLeft (9h) → A (6h/bottom) → derived from rotation
    pub fn legion_go2_left() -> Self {
        Self {
            stick_rotation: StickRotation::Cw90,
            use_left_stick: true,
            button_rules: vec![
                // D-pad → ABXY reverse remap (confirmed rotation)
                // Joy-Con horizontal left: physical D-pad is reported as ABXY
                ButtonRule::new(BTN_X, BTN_DPAD_UP),     // Physical DUp → XInput X → output DUp (CONFIRMED)
                ButtonRule::new(BTN_Y, BTN_DPAD_RIGHT),  // Physical DRight → XInput Y → output DRight
                ButtonRule::new(BTN_B, BTN_DPAD_DOWN),   // Physical DDown → XInput B → output DDown
                ButtonRule::new(BTN_A, BTN_DPAD_LEFT),   // Physical DLeft → XInput A → output DLeft
                // Shoulder buttons: Joy-Con SL/SR swap. Physical LB could come as either LB or RB.
                ButtonRule::new(BTN_RB, BTN_LB),  // Physical LB → XInput RB → output LB (CONFIRMED)
                ButtonRule::new(BTN_LB, BTN_LB),  // Fallback: XInput LB → output LB (rail button)
                // DPad bits pass-through (in case firmware sends actual DPad)
                ButtonRule::new(BTN_DPAD_UP, BTN_DPAD_UP),
                ButtonRule::new(BTN_DPAD_DOWN, BTN_DPAD_DOWN),
                ButtonRule::new(BTN_DPAD_LEFT, BTN_DPAD_LEFT),
                ButtonRule::new(BTN_DPAD_RIGHT, BTN_DPAD_RIGHT),
                // Functional buttons
                ButtonRule::new(BTN_BACK, BTN_BACK),      // Minus/View → Back
                ButtonRule::new(BTN_START, BTN_START),     // May appear via combo
                ButtonRule::new(BTN_LTHUMB, BTN_LTHUMB),  // L3 stick press
                ButtonRule::new(BTN_RTHUMB, BTN_RTHUMB),  // Pass-through (unlikely but safe)
            ],
            // NOTE: Physical LT trigger does NOT register in XInput at all.
            // Joy-Con horizontal mode has no ZL/ZR.
            pass_analog_triggers: true,
            lb_to_left_trigger: false,
            rb_to_right_trigger: false,
        }
    }

    /// Default remap for the RIGHT controller (Legion Go 2).
    ///
    /// CONFIRMED by hardware testing:
    /// - Physical A → XInput X (0x4000) — rotated 90° CW like Joy-Con
    /// - Physical B → XInput A (0x1000)
    /// - Physical X → XInput Y (0x8000)
    /// - Physical Y → XInput B (0x2000)
    /// - Physical stick → XInput Left Stick, rotated 90° CCW
    /// - Physical RB → XInput LB (swapped, same as left ctrl LB→RB)
    /// - Physical Menu → XInput Start (pass through)
    /// - Physical R3 → XInput LThumb (remap to RThumb)
    /// - Physical triggers → NOT detected (Joy-Con horizontal mode)
    /// - Physical M2 paddle → XInput Back / WGI View
    pub fn legion_go2_right() -> Self {
        Self {
            stick_rotation: StickRotation::Ccw90,
            use_left_stick: true,
            button_rules: vec![
                // ABXY reverse rotation (90° CW diamond rotation, CONFIRMED by user)
                // Physical A → XInput X → output A (CONFIRMED: "жму A показывает X")
                ButtonRule::new(BTN_X, BTN_A),
                // Physical B → XInput A → output B (CONFIRMED: "на B - A")
                ButtonRule::new(BTN_A, BTN_B),
                // Physical X → XInput Y → output X (CONFIRMED: "X - Y")
                ButtonRule::new(BTN_Y, BTN_X),
                // Physical Y → XInput B → output Y (derived from rotation pattern)
                ButtonRule::new(BTN_B, BTN_Y),
                // Shoulder buttons: Joy-Con SL/SR swap. Physical RB could come as either LB or RB.
                ButtonRule::new(BTN_LB, BTN_RB),  // Physical RB → XInput LB → output RB
                ButtonRule::new(BTN_RB, BTN_RB),  // Fallback: XInput RB → output RB (CONFIRMED by mapper: 0x0200)
                // DPad pass-through (in case firmware sends actual DPad)
                ButtonRule::new(BTN_DPAD_UP, BTN_DPAD_UP),
                ButtonRule::new(BTN_DPAD_DOWN, BTN_DPAD_DOWN),
                ButtonRule::new(BTN_DPAD_LEFT, BTN_DPAD_LEFT),
                ButtonRule::new(BTN_DPAD_RIGHT, BTN_DPAD_RIGHT),
                // Functional buttons
                ButtonRule::new(BTN_START, BTN_START),     // Menu/Plus → Start
                ButtonRule::new(BTN_BACK, BTN_BACK),       // M2 paddle → Back/View (CONFIRMED)
                ButtonRule::new(BTN_LTHUMB, BTN_RTHUMB),   // R3: stick is Left, remap to Right Thumb
                ButtonRule::new(BTN_RTHUMB, BTN_RTHUMB),   // Pass-through (unlikely but safe)
            ],
            pass_analog_triggers: true,
            lb_to_left_trigger: false,
            rb_to_right_trigger: false,
        }
    }

    /// No remapping (identity / pass-through).
    pub fn identity() -> Self {
        Self {
            stick_rotation: StickRotation::None,
            use_left_stick: true,
            button_rules: vec![
                ButtonRule::new(BTN_A, BTN_A),
                ButtonRule::new(BTN_B, BTN_B),
                ButtonRule::new(BTN_X, BTN_X),
                ButtonRule::new(BTN_Y, BTN_Y),
                ButtonRule::new(BTN_DPAD_UP, BTN_DPAD_UP),
                ButtonRule::new(BTN_DPAD_DOWN, BTN_DPAD_DOWN),
                ButtonRule::new(BTN_DPAD_LEFT, BTN_DPAD_LEFT),
                ButtonRule::new(BTN_DPAD_RIGHT, BTN_DPAD_RIGHT),
                ButtonRule::new(BTN_LB, BTN_LB),
                ButtonRule::new(BTN_RB, BTN_RB),
                ButtonRule::new(BTN_START, BTN_START),
                ButtonRule::new(BTN_BACK, BTN_BACK),
                ButtonRule::new(BTN_LTHUMB, BTN_LTHUMB),
                ButtonRule::new(BTN_RTHUMB, BTN_RTHUMB),
            ],
            pass_analog_triggers: true,
            lb_to_left_trigger: false,
            rb_to_right_trigger: false,
        }
    }
}

// ─── Remapped state ────────────────────────────────────────────────

/// Controller state after Joy-Con remapping, ready for aggregation.
#[derive(Debug, Default, Clone)]
pub struct RemappedState {
    pub stick_x: i16,
    pub stick_y: i16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub buttons: u16,

    // Normalized for display
    pub stick_x_norm: f32,
    pub stick_y_norm: f32,
    pub left_trigger_norm: f32,
    pub right_trigger_norm: f32,
}

fn normalize_stick(val: i16) -> f32 {
    if val >= 0 {
        val as f32 / 32767.0
    } else {
        val as f32 / 32768.0
    }
}

// ─── Apply remap ───────────────────────────────────────────────────

/// Apply the remap profile to raw XInput state from one controller.
pub fn apply_remap(raw: &XInputControllerState, profile: &RemapProfile) -> RemappedState {
    let mut out = RemappedState::default();

    // ── Stick ──
    let (src_x, src_y) = if profile.use_left_stick {
        (raw.left_stick_x, raw.left_stick_y)
    } else {
        (raw.right_stick_x, raw.right_stick_y)
    };
    let (rx, ry) = rotate_stick(src_x, src_y, profile.stick_rotation);
    out.stick_x = rx;
    out.stick_y = ry;
    out.stick_x_norm = normalize_stick(rx);
    out.stick_y_norm = normalize_stick(ry);

    // ── Buttons ──
    let raw_buttons = raw.buttons;
    for rule in &profile.button_rules {
        if raw_buttons & rule.input != 0 {
            out.buttons |= rule.output;
        }
    }

    // ── Triggers ──
    if profile.pass_analog_triggers {
        out.left_trigger = raw.left_trigger;
        out.right_trigger = raw.right_trigger;
    }
    // Override with button-to-trigger conversion
    if profile.lb_to_left_trigger && (raw_buttons & BTN_LB != 0) {
        out.left_trigger = 255;
    }
    if profile.rb_to_right_trigger && (raw_buttons & BTN_RB != 0) {
        out.right_trigger = 255;
    }
    out.left_trigger_norm = out.left_trigger as f32 / 255.0;
    out.right_trigger_norm = out.right_trigger as f32 / 255.0;

    out
}

/// Apply remap using WGI Gamepad data (f64 sticks/triggers).
/// WGI provides the SAME Joy-Con mapping as XInput but WITH analog triggers.
pub fn apply_remap_wgi(wgi: &WgiGamepadState, profile: &RemapProfile) -> RemappedState {
    // Convert WGI f64 values to XInput-compatible format
    let fake_xinput = XInputControllerState {
        connected: wgi.connected,
        left_stick_x: f64_to_i16(wgi.left_stick_x),
        left_stick_y: f64_to_i16(wgi.left_stick_y),
        right_stick_x: f64_to_i16(wgi.right_stick_x),
        right_stick_y: f64_to_i16(wgi.right_stick_y),
        left_trigger: (wgi.left_trigger * 255.0).clamp(0.0, 255.0) as u8,
        right_trigger: (wgi.right_trigger * 255.0).clamp(0.0, 255.0) as u8,
        buttons: wgi_buttons_to_xinput(wgi.buttons),
        ..Default::default()
    };
    apply_remap(&fake_xinput, profile)
}

fn f64_to_i16(v: f64) -> i16 {
    if v >= 0.0 {
        (v.clamp(0.0, 1.0) * 32767.0) as i16
    } else {
        (v.clamp(-1.0, 0.0) * 32768.0) as i16
    }
}

/// Convert WGI GamepadButtons (u32) to XInput wButtons (u16).
/// WGI GamepadButtons layout:
///   Menu=0x01, View=0x02, A=0x04, B=0x08, X=0x10, Y=0x20,
///   DPadUp=0x40, DPadDown=0x80, DPadLeft=0x100, DPadRight=0x200,
///   LeftShoulder=0x400, RightShoulder=0x800,
///   LeftThumbstick=0x1000, RightThumbstick=0x2000,
///   Paddle1=0x4000, Paddle2=0x8000, Paddle3=0x10000, Paddle4=0x20000
fn wgi_buttons_to_xinput(wgi: u32) -> u16 {
    let mut xi: u16 = 0;
    if wgi & 0x01 != 0 { xi |= BTN_START; }     // Menu → Start
    if wgi & 0x02 != 0 { xi |= BTN_BACK; }      // View → Back
    if wgi & 0x04 != 0 { xi |= BTN_A; }          // A
    if wgi & 0x08 != 0 { xi |= BTN_B; }          // B
    if wgi & 0x10 != 0 { xi |= BTN_X; }          // X
    if wgi & 0x20 != 0 { xi |= BTN_Y; }          // Y
    if wgi & 0x40 != 0 { xi |= BTN_DPAD_UP; }    // DPadUp
    if wgi & 0x80 != 0 { xi |= BTN_DPAD_DOWN; }  // DPadDown
    if wgi & 0x100 != 0 { xi |= BTN_DPAD_LEFT; }  // DPadLeft
    if wgi & 0x200 != 0 { xi |= BTN_DPAD_RIGHT; } // DPadRight
    if wgi & 0x400 != 0 { xi |= BTN_LB; }         // LeftShoulder
    if wgi & 0x800 != 0 { xi |= BTN_RB; }         // RightShoulder
    if wgi & 0x1000 != 0 { xi |= BTN_LTHUMB; }    // LeftThumbstick
    if wgi & 0x2000 != 0 { xi |= BTN_RTHUMB; }    // RightThumbstick
    xi
}

// ─── Aggregate ─────────────────────────────────────────────────────

/// Combined virtual controller state (output of aggregation).
#[derive(Debug, Default, Clone)]
pub struct AggregatedXInput {
    pub left_stick_x: i16,
    pub left_stick_y: i16,
    pub right_stick_x: i16,
    pub right_stick_y: i16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub buttons: u16,
}

/// Aggregate remapped left and right controllers into one virtual gamepad.
///
/// Left controller's stick → Left Stick.
/// Right controller's stick → Right Stick.
/// Buttons and triggers are merged with OR / max.
pub fn aggregate_remapped(
    left: Option<&RemappedState>,
    right: Option<&RemappedState>,
) -> AggregatedXInput {
    let mut out = AggregatedXInput::default();

    if let Some(l) = left {
        out.left_stick_x = l.stick_x;
        out.left_stick_y = l.stick_y;
        out.left_trigger = l.left_trigger;
        out.buttons |= l.buttons;
    }

    if let Some(r) = right {
        // Right controller stick → Right Stick
        out.right_stick_x = r.stick_x;
        out.right_stick_y = r.stick_y;
        out.right_trigger = r.right_trigger;
        out.buttons |= r.buttons;
    }

    out
}

// ─── Button name helper ────────────────────────────────────────────

pub fn decode_buttons(bits: u16) -> Vec<&'static str> {
    let mut names = Vec::new();
    if bits & BTN_A != 0 { names.push("A"); }
    if bits & BTN_B != 0 { names.push("B"); }
    if bits & BTN_X != 0 { names.push("X"); }
    if bits & BTN_Y != 0 { names.push("Y"); }
    if bits & BTN_DPAD_UP != 0 { names.push("DUp"); }
    if bits & BTN_DPAD_DOWN != 0 { names.push("DDown"); }
    if bits & BTN_DPAD_LEFT != 0 { names.push("DLeft"); }
    if bits & BTN_DPAD_RIGHT != 0 { names.push("DRight"); }
    if bits & BTN_LB != 0 { names.push("LB"); }
    if bits & BTN_RB != 0 { names.push("RB"); }
    if bits & BTN_START != 0 { names.push("Start"); }
    if bits & BTN_BACK != 0 { names.push("Back"); }
    if bits & BTN_LTHUMB != 0 { names.push("LThumb"); }
    if bits & BTN_RTHUMB != 0 { names.push("RThumb"); }
    names
}
