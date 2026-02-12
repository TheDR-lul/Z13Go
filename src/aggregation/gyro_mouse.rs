//! Gyro data -> Windows SendInput mouse movement.

#[derive(Debug, Default)]
pub struct GyroMouse {
    pub enabled: bool,
    pub sensitivity: f32,
    pub last_x: f32,
    pub last_y: f32,
}

impl GyroMouse {
    pub fn new() -> Self {
        Self {
            enabled: false,
            sensitivity: 1.0,
            last_x: 0.0,
            last_y: 0.0,
        }
    }

    /// Update cursor via SendInput (placeholder; full impl uses windows crate).
    pub fn update(&mut self, _gyro_x: f32, _gyro_y: f32) {
        if !self.enabled {
            return;
        }
    }
}
