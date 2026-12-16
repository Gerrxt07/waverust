use crate::{theme::Palette, widgets::accent_button};
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Ui};
use waverust_app::Studio;
use waverust_core::{Action, display_name};

pub fn library_panel(studio: &mut Studio, ui: &mut Ui, command: &mut Option<Action>) {
    let palette = Palette::new(&studio.preferences);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Sample library")
                .strong()
                .size(13.5)
                .color(palette.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !studio.samples.is_empty() {
                Frame::new()
                    .fill(palette.recessed)
                    .stroke(Stroke::new(1.0_f32, palette.hairline))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(6, 1))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(studio.samples.len().to_string())
                                .monospace()
                                .size(11.0)
                                .color(palette.muted),
                        );
                    });
            }
        });
    });
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        if ui
            .button(RichText::new("Choose folder…").size(12.0))
            .clicked()
        {
            *command = Some(Action::Library);
        }
        if let Some(folder) = &studio.preferences.folder {
            ui.add(
                egui::Label::new(
                    RichText::new(display_name(folder))
                        .size(11.5)
                        .color(palette.muted),
                )
                .truncate(),
            )
            .on_hover_text(folder.display().to_string());
        }
    });

    ui.add_space(6.0);
    Frame::new()
        .fill(palette.recessed)
        .stroke(Stroke::new(1.0_f32, palette.hairline))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut studio.search)
                    .frame(false)
                    .hint_text("Search samples")
                    .desired_width(f32::INFINITY),
            );
        });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                studio.sample.is_some(),
                egui::Button::new(RichText::new("Preview").size(12.0)),
            )
            .clicked()
        {
            *command = Some(Action::Preview);
        }
        let insert_label = if studio.beat_mode {
            "Add to pattern"
        } else {
            "Insert at playhead"
        };
        let insert_clicked = if studio.sample.is_some() {
            accent_button(ui, &palette, insert_label).clicked()
        } else {
            ui.add_enabled(
                false,
                egui::Button::new(RichText::new(insert_label).size(12.0)),
            )
            .clicked()
        };
        if insert_clicked {
            *command = Some(if studio.beat_mode {
                Action::BeatSample
            } else {
                Action::Insert
            });
        }
    });

    ui.add_space(4.0);
    ui.separator();

    if studio.samples.is_empty() {
        ui.add_space(6.0);
        palette.card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("Choose a local folder with kicks, loops or other audio.")
                    .size(12.0)
                    .color(palette.muted),
            );
        });
        return;
    }

    let filter = studio.search.to_lowercase();
    let visible: Vec<_> = studio
        .samples
        .iter()
        .filter(|path| display_name(path).to_lowercase().contains(&filter))
        .collect();
    if visible.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new("No matches").size(12.0).color(palette.muted));
    }
    egui::ScrollArea::vertical().show_rows(ui, 24.0, visible.len(), |ui, range| {
        for path in &visible[range] {
            let is_selected = studio.sample.as_ref() == Some(path);
            let fill = if is_selected {
                palette.panel.lerp_to_gamma(palette.accent, 0.24)
            } else {
                Color32::TRANSPARENT
            };
            let stroke = if is_selected {
                Stroke::new(1.0_f32, palette.accent)
            } else {
                Stroke::NONE
            };
            let response = ui
                .add_sized(
                    [ui.available_width(), 22.0],
                    egui::Button::new(RichText::new(display_name(path)).size(12.0).color(
                        if is_selected {
                            palette.text
                        } else {
                            palette.muted
                        },
                    ))
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(4))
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
