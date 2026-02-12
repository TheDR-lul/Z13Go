//! Deadzone and axis calibration.

#[derive(Debug, Clone)]
pub struct AxisCalibration {
    pub deadzone: f32,
    pub max_value: f32,
}

impl Default for AxisCalibration {
    fn default() -> Self {
        Self {
            deadzone: 0.15,
            max_value: 1.0,
        }
    }
}

/// Apply deadzone: values in [-deadzone, deadzone] become 0; rest scaled to [-1, 1].
pub fn apply_deadzone(value: f32, deadzone: f32) -> f32 {
    if value.abs() <= deadzone {
        return 0.0;
    }
    let sign = value.signum();
    let scaled = (value.abs() - deadzone) / (1.0 - deadzone);
    sign * scaled.min(1.0)
}
