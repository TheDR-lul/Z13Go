//! Debug panel (main debug is in app.rs draw_debug_tab now).

use crate::app::AppState;
use eframe::egui;

pub fn panel(ui: &mut egui::Ui, state: &AppState) {
    ui.label(format!(
        "ViGEm: {}",
        if state.vigem_connected { "connected" } else { "not connected" }
    ));
}
