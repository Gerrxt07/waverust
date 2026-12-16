#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod audio;
mod beat;
mod beat_ui;

mod file_drop;
mod preferences;
mod session;
mod storage;
mod tempo;
mod theme;
mod ui;

fn main() -> eframe::Result {
    let mut options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1370.0, 850.0])
            .with_min_inner_size([950.0, 600.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/waverust.png")) {
        options.viewport = options.viewport.with_icon(icon);
    }
    eframe::run_native(
        "WaveRust",
        options,
        Box::new(|cc| Ok(Box::new(app::Studio::new(&cc.egui_ctx)))),
    )
}
