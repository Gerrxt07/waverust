use crate::theme::Palette;
use eframe::egui::{self, RichText, Ui};
use waverust_app::Studio;
use waverust_core::{Action, display_name};

pub fn library_panel(studio: &mut Studio, ui: &mut Ui, command: &mut Option<Action>) {
    let palette = Palette::new(&studio.preferences);
    ui.heading("Sample library");
    ui.add_space(8.0);
    if ui.button("Choose folder…").clicked() {
        *command = Some(Action::Library);
    }
    if let Some(folder) = &studio.preferences.folder {
        ui.add(
            egui::Label::new(RichText::new(display_name(folder)).color(palette.muted)).truncate(),
        )
        .on_hover_text(folder.display().to_string());
    }
    ui.add_space(6.0);
    ui.add(
        egui::TextEdit::singleline(&mut studio.search)
            .hint_text("Search samples")
            .desired_width(f32::INFINITY),
    );
    ui.horizontal(|ui| {
        if ui
            .add_enabled(studio.sample.is_some(), egui::Button::new("Preview"))
            .clicked()
        {
            *command = Some(Action::Preview);
        }
        if ui
            .add_enabled(
                studio.sample.is_some(),
                egui::Button::new(if studio.beat_mode {
                    "Add to pattern"
                } else {
                    "Insert at playhead"
                }),
            )
            .clicked()
        {
            *command = Some(if studio.beat_mode {
                Action::BeatSample
            } else {
                Action::Insert
            });
        }
    });
    ui.separator();
    if studio.samples.is_empty() {
        ui.label(
            RichText::new("Choose a local folder with kicks, loops or other audio.")
                .color(palette.muted),
        );
        return;
    }
    let filter = studio.search.to_lowercase();
    let visible: Vec<_> = studio
        .samples
        .iter()
        .filter(|path| display_name(path).to_lowercase().contains(&filter))
        .collect();
    if visible.is_empty() {
        ui.label("No matches");
    }
    egui::ScrollArea::vertical().show_rows(ui, 24.0, visible.len(), |ui, range| {
        for path in &visible[range] {
            let response = ui
                .add_sized(
                    [ui.available_width(), 22.0],
                    egui::Button::new(display_name(path))
                        .selected(studio.sample.as_ref() == Some(path))
                        .truncate(),
                )
                .on_hover_text(path.display().to_string());
            if response.clicked() || response.double_clicked() {
                studio.sample = Some((*path).clone());
            }
            if response.double_clicked() {
                *command = Some(if studio.beat_mode {
                    Action::BeatSample
                } else {
                    Action::Insert
                });
            }
        }
    });
}
