use crate::{
    app::{Studio, name},
    beat::{MAX_BARS, MAX_LANES, STEPS_PER_BAR},
    preferences::Action,
    tempo::beat_frames,
};
use eframe::egui::{self, Color32, RichText, Ui, vec2};

impl Studio {
    pub fn beat_maker(&mut self, ui: &mut Ui, command: &mut Option<Action>) {
        let mut draft = self.session.pattern.clone();
        let mut changed = false;
        let mut remove = None;
        let available = self.pending.is_none();
        let accent = Color32::from_rgb(
            self.preferences.accent[0],
            self.preferences.accent[1],
            self.preferences.accent[2],
        );
        let step_frames = beat_frames(self.session.bpm) / 4.0;
        let play_step = self.beat_playing.then(|| {
            ((self.beat_position as f64 / step_frames).floor() as usize)
                % (draft.bars * STEPS_PER_BAR)
        });

        ui.heading("Beat Maker");
        ui.add_space(6.0);
        ui.add_enabled_ui(available, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(draft.lanes.is_empty(), egui::Button::new("Load drum kit"))
                    .clicked()
                {
                    *command = Some(Action::LoadKit);
                }
                if ui
                    .add_enabled(draft.lanes.len() < MAX_LANES, egui::Button::new("+ Sample"))
                    .clicked()
                {
                    *command = Some(Action::BeatSample);
                }
                ui.separator();
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut draft.bars)
                            .range(1..=MAX_BARS)
                            .suffix(" bar(s)"),
                    )
                    .changed();
                ui.add(
                    egui::DragValue::new(&mut self.beat_repeats)
                        .range(1..=32)
                        .suffix(" repeat(s)"),
                );
                if ui
                    .add_enabled(
                        !draft.lanes.is_empty(),
                        egui::Button::new("Place at editor playhead"),
                    )
                    .clicked()
                {
                    *command = Some(Action::PlaceBeat);
                }
            });
            if draft.lanes.is_empty() {
                ui.add_space(16.0);
                ui.label("Load the drum kit or add samples from your library to start a pattern.");
                return;
            }
            ui.add_space(12.0);
            egui::ScrollArea::both()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let step_width = ((ui.available_width() - 230.0) / STEPS_PER_BAR as f32 - 5.0)
                        .clamp(23.0, 42.0);
                    egui::Grid::new("pattern")
                        .spacing(vec2(5.0, 6.0))
                        .striped(true)
                        .show(ui, |ui| {
                            ui.strong("Sample");
                            ui.label("Gain");
                            ui.label("Mute");
                            ui.label("");
                            for bar in 0..draft.bars {
                                if bar > 0 {
                                    ui.label("");
                                }
                                for step in 0..STEPS_PER_BAR {
                                    if step % 4 == 0 {
                                        ui.label(
                                            RichText::new(format!("{}.{}", bar + 1, step / 4 + 1))
                                                .small()
                                                .strong(),
                                        );
                                    } else {
                                        ui.label("");
                                    }
                                }
                            }
                            ui.end_row();
                            for (row, lane) in draft.lanes.iter_mut().enumerate() {
                                ui.add_sized(
                                    [108.0, 26.0],
                                    egui::Label::new(name(&lane.sample)).truncate(),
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
                                if ui.small_button("×").on_hover_text("Remove lane").clicked() {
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
                                            Color32::from_rgb(216, 226, 238)
                                        } else {
                                            Color32::from_rgb(231, 236, 244)
                                        };
                                        let stroke = if play_step == Some(index) {
                                            egui::Stroke::new(
                                                2.0_f32,
                                                Color32::from_rgb(181, 81, 49),
                                            )
                                        } else {
                                            egui::Stroke::new(
                                                1.0_f32,
                                                Color32::from_rgb(173, 187, 205),
                                            )
                                        };
                                        let response = ui
                                            .add_sized(
                                                [step_width, 32.0],
                                                egui::Button::new("")
                                                    .fill(background)
                                                    .stroke(stroke),
                                            )
                                            .on_hover_text(format!(
                                                "{} · Bar {} · Step {}",
                                                name(&lane.sample),
                                                bar + 1,
                                                step + 1
                                            ));
                                        let dot = if active {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgb(112, 132, 155)
                                        };
                                        ui.painter().circle_filled(
                                            response.rect.center(),
                                            if active { 3.2 } else { 1.4 },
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
        if let Some(row) = remove {
            draft.lanes.remove(row);
            changed = true;
        }
        if changed {
            let bars_changed = draft.bars != self.session.pattern.bars;
            self.store_undo();
            self.session.pattern = draft;
            if bars_changed {
                self.restart_beat();
            } else {
                self.refresh_beat();
            }
        }
    }
}
