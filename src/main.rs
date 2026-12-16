#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod audio;
mod preferences;
mod session;
mod storage;
mod tempo;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1370.0, 850.0])
            .with_min_inner_size([950.0, 600.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "WaveRust",
        options,
        Box::new(|cc| Ok(Box::new(app::Studio::new(&cc.egui_ctx)))),
    )
}
