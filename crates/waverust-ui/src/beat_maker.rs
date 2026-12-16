use crate::{theme::Palette, widgets::accent_button};
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Ui, vec2};
use waverust_app::Studio;
use waverust_core::{Action, MAX_BARS, MAX_LANES, STEPS_PER_BAR, beat_frames, display_name};

pub fn beat_maker(studio: &mut Studio, ui: &mut Ui, command: &mut Option<Action>) {
    let mut draft = studio.session.pattern.clone();
    let mut changed = false;
    let mut remove = None;
    let available = studio.pending.is_none();
    let palette = Palette::new(&studio.preferences);
    let accent = palette.accent;
    let step_frames = beat_frames(studio.session.bpm) / 4.0;
    let play_step = studio.beat_playing.then(|| {
        ((studio.beat_position as f64 / step_frames).floor() as usize)
            % (draft.bars * STEPS_PER_BAR)
    });

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Beat Maker")
                .strong()
                .size(14.0)
                .color(palette.text),
        );
        ui.add_space(6.0);
        ui.add_enabled_ui(available, |ui| {
            if ui
                .add_enabled(
                    draft.lanes.is_empty(),
                    egui::Button::new(RichText::new("Load drum kit").size(12.0)),
                )
                .clicked()
            {
                *command = Some(Action::LoadKit);
            }
            if ui
                .add_enabled(
                    draft.lanes.len() < MAX_LANES,
                    egui::Button::new(RichText::new("+ Sample").size(12.0)),
                )
                .clicked()
            {
                *command = Some(Action::BeatSample);
            }
            ui.separator();
            palette.readout_frame().show(ui, |ui| {
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut draft.bars)
                            .range(1..=MAX_BARS)
                            .suffix(" bar(s)"),
                    )
                    .changed();
                ui.add(
                    egui::DragValue::new(&mut studio.beat_repeats)
                        .range(1..=32)
                        .suffix(" repeat(s)"),
                );
            });
            let place_clicked = if !draft.lanes.is_empty() {
                accent_button(ui, &palette, "Place at editor playhead").clicked()
            } else {
                ui.add_enabled(
                    false,
                    egui::Button::new(RichText::new("Place at editor playhead").size(12.0)),
                )
                .clicked()
            };
            if place_clicked {
                *command = Some(Action::PlaceBeat);
            }
        });
    });

    ui.add_space(8.0);
    if draft.lanes.is_empty() {
        palette.card_frame().show(ui, |ui| {
            ui.label(
                RichText::new(
                    "Load the drum kit or add samples from your library to start a pattern.",
                )
                .size(12.5)
                .color(palette.muted),
            );
        });
        return;
    }

    ui.add_enabled_ui(available, |ui| {
        Frame::new()
            .fill(palette.chrome)
            .stroke(Stroke::new(1.0_f32, palette.hairline))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                egui::ScrollArea::both()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let step_width = ((ui.available_width() - 240.0) / STEPS_PER_BAR as f32
                            - 5.0)
                            .clamp(22.0, 40.0);
                        egui::Grid::new("pattern")
                            .spacing(vec2(5.0, 6.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("Sample")
                                        .strong()
                                        .size(11.5)
                                        .color(palette.muted),
                                );
                                ui.label(RichText::new("Gain").size(11.5).color(palette.muted));
                                ui.label(RichText::new("Mute").size(11.5).color(palette.muted));
                                ui.label("");
                                for bar in 0..draft.bars {
                                    if bar > 0 {
                                        ui.label("");
                                    }
                                    for step in 0..STEPS_PER_BAR {
                                        if step % 4 == 0 {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{}.{}",
                                                    bar + 1,
                                                    step / 4 + 1
                                                ))
                                                .monospace()
                                                .size(10.5)
                                                .strong()
                                                .color(palette.muted),
                                            );
                                        } else {
                                            ui.label("");
                                        }
                                    }
                                }
                                ui.end_row();
                                for (row, lane) in draft.lanes.iter_mut().enumerate() {
                                    ui.add_sized(
                                        [108.0, 28.0],
                                        egui::Label::new(
                                            RichText::new(display_name(&lane.sample))
                                                .size(12.0)
                                                .color(if lane.mute {
                                                    palette.muted
                                                } else {
                                                    palette.text
                                                }),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(lane.sample.display().to_string());
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut lane.gain)
                                                .range(0.0..=2.0)
                                                .speed(0.01)
                                                .fixed_decimals(2),
                                        )
                                        .changed();
                                    changed |= ui.checkbox(&mut lane.mute, "").changed();
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("×").size(12.0).color(palette.muted),
                                            )
                                            .fill(Color32::TRANSPARENT)
                                            .stroke(Stroke::NONE)
                                            .small(),
                                        )
                                        .on_hover_text("Remove lane")
                                        .clicked()
                                    {
                                        remove = Some(row);
                                    }
                                    for bar in 0..draft.bars {
                                        if bar > 0 {
                                            ui.label(" ");
                                        }
                                        for step in 0..STEPS_PER_BAR {
                                            let index = bar * STEPS_PER_BAR + step;
                                            let mask = 1_u64 << index;
                                            let active = lane.steps & mask != 0;
                                            let background = if active {
                                                accent
                                            } else if (step / 4) % 2 == 0 {
                                                palette.recessed
                                            } else {
                                                palette.panel
                                            };
                                            let stroke = if play_step == Some(index) {
                                                Stroke::new(2.0_f32, palette.playhead)
                                            } else if active {
                                                Stroke::new(1.0_f32, accent)
                                            } else {
                                                Stroke::new(1.0_f32, palette.hairline)
                                            };
                                            let response = ui
                                                .add_sized(
                                                    [step_width, 32.0],
                                                    egui::Button::new("")
                                                        .fill(background)
                                                        .stroke(stroke)
                                                        .corner_radius(CornerRadius::same(4)),
                                                )
                                                .on_hover_text(format!(
                                                    "{} · Bar {} · Step {}",
                                                    display_name(&lane.sample),
                                                    bar + 1,
                                                    step + 1
                                                ));
                                            let dot = if active {
                                                palette.on_accent()
                                            } else {
                                                palette.muted
                                            };
                                            ui.painter().circle_filled(
                                                response.rect.center(),
                                                if active { 3.0 } else { 1.3 },
                                                dot,
                                            );
                                            if response.clicked() {
                                                lane.steps ^= mask;
                                                changed = true;
                                            }
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            });
    });

    if let Some(row) = remove {
        draft.lanes.remove(row);
        changed = true;
    }
    if changed {
        let bars_changed = draft.bars != studio.session.pattern.bars;
        studio.store_undo();
        studio.session.pattern = draft;
        if bars_changed {
            studio.restart_beat();
        } else {
            studio.refresh_beat();
        }
    }
}
