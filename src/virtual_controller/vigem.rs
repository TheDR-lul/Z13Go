//! ViGEm client: create and update Xbox 360 target.

use crate::aggregation::XInputState;
use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};

pub struct VigemTarget {
    target: Xbox360Wired<Client>,
}

pub fn connect_vigem() -> Result<VigemTarget, vigem_client::Error> {
    let client = Client::connect()?;
    let mut target = Xbox360Wired::new(client, TargetId::default());
    target.plugin()?;
    target.wait_ready()?;
    Ok(VigemTarget { target })
}

impl VigemTarget {
    pub fn update(&mut self, state: &XInputState) -> Result<(), vigem_client::Error> {
        let buttons = XButtons::from(state.buttons);
        let gamepad = XGamepad {
            buttons,
            left_trigger: state.left_trigger,
            right_trigger: state.right_trigger,
            thumb_lx: state.left_stick_x,
            thumb_ly: state.left_stick_y,
            thumb_rx: state.right_stick_x,
            thumb_ry: state.right_stick_y,
        };
        self.target.update(&gamepad)
    }
}
