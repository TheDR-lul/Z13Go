//! Z13Go: Legion Go 2 dual controller HID analyzer and XInput aggregator.
//! Entry point: initializes logging and runs the egui application.

use anyhow::Result;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

mod app;
mod aggregation;
mod debug;
mod gui;
mod hid_layer;
mod input_engine;
mod parser;
mod virtual_controller;
mod wgi;
mod xinput;

fn main() -> Result<()> {
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(tracing_subscriber::fmt::layer().with_target(true))
        .init();

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([800.0, 600.0])
            .with_title("Z13Go — Legion Go 2 Controller Aggregator"),
        ..Default::default()
    };

    eframe::run_native(
        "Z13Go",
        options,
        Box::new(|cc| Ok(Box::new(app::Z13GoApp::new(cc)))),
    )
    .map_err(|e| anyhow::anyhow!("eframe run_native: {}", e))?;

    Ok(())
}
