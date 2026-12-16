use crate::{shortcuts, theme::Palette};
use eframe::egui::{self, Context, RichText};
use waverust_app::Studio;
use waverust_core::{Action, Preferences, Theme, ZoomAnchor};

pub fn settings_panel(studio: &mut Studio, ctx: &Context) {
    let palette = Palette::new(&studio.preferences);
    let mut open = studio.settings;
    let mut changed = false;
    egui::Window::new("Settings")
        .open(&mut open)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.heading("Timeline");
            ui.horizontal(|ui| {
                ui.label("Zoom around");
                changed |= ui
                    .radio_value(
                        &mut studio.preferences.zoom_anchor,
                        ZoomAnchor::Playhead,
                        "Playhead",
                    )
                    .changed();
                changed |= ui
                    .radio_value(
                        &mut studio.preferences.zoom_anchor,
                        ZoomAnchor::Pointer,
                        "Mouse pointer",
                    )
                    .changed();
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.heading("Appearance");
                if ui.small_button("Reset colors").clicked() {
                    *studio.preferences.colors_mut() = studio.preferences.theme.colors();
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Theme");
                changed |= ui
                    .selectable_value(&mut studio.preferences.theme, Theme::Light, "Light")
                    .changed();
                changed |= ui
                    .selectable_value(&mut studio.preferences.theme, Theme::Dark, "Dark")
                    .changed();
            });
            egui::Grid::new("appearance").num_columns(2).show(ui, |ui| {
                let colors = studio.preferences.colors_mut();
                for (label, value) in [
                    ("Accent", &mut colors.accent),
                    ("Timeline", &mut colors.background),
                    ("Beat grid", &mut colors.grid),
                    ("Playhead", &mut colors.playhead),
                ] {
                    ui.label(label);
                    changed |= ui.color_edit_button_srgb(value).changed();
                    ui.end_row();
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.heading("Keyboard shortcuts");
                if ui.button("Restore defaults").clicked() {
                    studio.preferences.shortcuts = Preferences::default().shortcuts;
                    studio.binding = None;
                    changed = true;
                }
            });
            ui.label(
                RichText::new(
                    "Click a binding and press a key combination. Reusing one moves it to the new action.",
                )
                .color(palette.muted),
            );
            egui::ScrollArea::vertical().max_height(388.0).show(ui, |ui| {
                egui::Grid::new("shortcuts")
                    .striped(true)
                    .min_col_width(105.0)
                    .show(ui, |ui| {
                        for action in Action::ALL {
                            ui.label(action.label());
                            let label = if studio.binding == Some(action) {
                                "Press keys…".into()
                            } else {
                                studio.preferences.shortcuts.get(&action).map_or_else(
                                    || "Unassigned".into(),
                                    |b| shortcuts::format_binding(ctx, b),
                                )
                            };
                            if ui.button(label).clicked() {
                                studio.binding = Some(action);
                            }
                            if ui.small_button("Clear").clicked() {
                                studio.preferences.shortcuts.remove(&action);
                                studio.binding = None;
                                changed = true;
                            }
                            ui.end_row();
                        }
                    });
            });
        });
    studio.settings = open;
    if !open {
        studio.binding = None;
    }
    if changed {
        studio.persist_preferences();
    }
}
