#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

fn main() -> eframe::Result {
    if waverust_ui::setup_entry() {
        return Ok(());
    }
    waverust_ui::run()
}
