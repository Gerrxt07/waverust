use eframe::egui;
use waverust_app::{DialogService, Studio};
use waverust_core::{MAX_BPM, MAX_LANES, MIN_BPM, STEPS_PER_BAR, display_name};

use crate::timeline::grid::time;

pub(crate) struct SampleBuilder {
    open: bool,
    anchor: usize,
    repeats: usize,
    nudge_ms: i32,
    own_tempo: Option<f64>,
}

impl Default for SampleBuilder {
    fn default() -> Self {
        Self {
            open: false,
            anchor: 0,
            repeats: 1,
            nudge_ms: 0,
            own_tempo: None,
        }
    }
}

impl SampleBuilder {
    pub fn toggle(&mut self, studio: &mut Studio) {
        if self.open {
            self.close(studio);
        } else {
            self.open = true;
            self.anchor = studio.range.map_or(studio.cursor, |(start, _)| start);
        }
    }

    pub fn close(&mut self, studio: &mut Studio) {
        self.open = false;
        studio.stop_sample_preview();
    }

    pub fn show(&mut self, ctx: &egui::Context, studio: &mut Studio, dialogs: &dyn DialogService) {
        if !self.open {
            return;
        }
        let lang = studio.preferences.language;
        let t = |en, de| lang.text(en, de);
        let mut open = true;
        let mut pattern = studio.session.pattern.clone();
        let mut sample = None;
        let mut preview = false;
        let mut insert = false;
        let width = ctx.screen_rect().width();
        egui::Window::new(t("Sample Builder", "Sample-Baukasten"))
            .id(egui::Id::new("sample_builder"))
            .open(&mut open)
            .collapsible(false)
            .default_width((width - 100.0).clamp(580.0, 900.0))
            .show(ctx, |ui| {
                ui.add_enabled_ui(studio.pending.is_none(), |ui| {
                    ui.label(t(
                        "Place your samples on the project’s sixteenth-note grid.",
                        "Setze deine Samples auf das Sechzehntelraster des Projekts.",
                    ));
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                pattern.lanes.len() < MAX_LANES,
                                egui::Button::new(t("Add sample…", "Sample hinzufügen…")),
                            )
                            .clicked()
                        {
                            sample = dialogs.pick_audio_file();
                        }
                        ui.label(t("Pattern bars", "Takte im Pattern"));
                        for bars in 1..=4 {
                            ui.selectable_value(&mut pattern.bars, bars, bars.to_string());
                        }
                        ui.label(t("Repeats", "Wiederholungen"));
                        ui.add(egui::DragValue::new(&mut self.repeats).range(1..=64));
                        ui.label(t("Timing offset", "Zeitversatz"));
                        ui.add(
                            egui::DragValue::new(&mut self.nudge_ms)
                                .range(-50..=50)
                                .suffix(" ms"),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(t(
                                "Set start from playhead or selection",
                                "Start aus Abspielkopf oder Auswahl übernehmen",
                            ))
                            .clicked()
                        {
                            self.anchor = studio.range.map_or(studio.cursor, |(start, _)| start);
                        }
                        ui.monospace(time(studio.sample_pattern_start(
                            self.anchor,
                            self.nudge_ms,
                            self.own_tempo,
                        )));
                        let mut custom = self.own_tempo.is_some();
                        if ui
                            .checkbox(&mut custom, t("Own tempo", "Eigenes Tempo"))
                            .changed()
                        {
                            self.own_tempo = custom.then_some(studio.session.bpm);
                        }
                        if let Some(bpm) = &mut self.own_tempo {
                            ui.add(
                                egui::DragValue::new(bpm)
                                    .range(MIN_BPM..=MAX_BPM)
                                    .fixed_decimals(2)
                                    .speed(0.01)
                                    .suffix(" BPM"),
                            )
                            .on_hover_text(t(
                                "The chosen start is the first beat.",
                                "Der gewählte Start ist der erste Schlag.",
                            ));
                        } else {
                            ui.monospace(format!("{:.2} BPM", studio.session.bpm));
                        }
                    });
                    if pattern.lanes.is_empty() {
                        ui.separator();
                        ui.label(t(
                            "Add a kick, hi-hat or another one-shot to begin.",
                            "Füge zum Start eine Kick, Hi-Hat oder ein anderes Sample hinzu.",
                        ));
                    }
                    let mut remove = None;
                    egui::ScrollArea::vertical()
                        .max_height(380.0)
                        .show(ui, |ui| {
                            for bar in 0..pattern.bars {
                                ui.separator();
                                ui.heading(format!("{} {}", t("Bar", "Takt"), bar + 1));
                                for (index, lane) in pattern.lanes.iter_mut().enumerate() {
                                    ui.push_id((bar, index), |ui| {
                                        ui.horizontal(|ui| {
                                            ui.add_sized(
                                                [108.0, 24.0],
                                                egui::Label::new(display_name(&lane.sample))
                                                    .truncate(),
                                            );
                                            for step in 0..STEPS_PER_BAR {
                                                if step > 0 && step % 4 == 0 {
                                                    ui.add_space(5.0);
                                                }
                                                let mask = 1u64 << (bar * STEPS_PER_BAR + step);
                                                let button = egui::Button::selectable(
                                                    lane.steps & mask != 0,
                                                    (step + 1).to_string(),
                                                );
                                                if ui.add_sized([22.0, 23.0], button).clicked() {
                                                    lane.steps ^= mask;
                                                }
                                            }
                                            if bar == 0 {
                                                ui.checkbox(&mut lane.mute, t("Mute", "Stumm"));
                                                ui.add(
                                                    egui::DragValue::new(&mut lane.gain)
                                                        .range(0.0..=2.0)
                                                        .speed(0.01)
                                                        .fixed_decimals(2)
                                                        .prefix("×"),
                                                )
                                                .on_hover_text(t("Sample gain", "Sample-Pegel"));
                                                if ui
                                                    .small_button("×")
                                                    .on_hover_text(t(
                                                        "Remove sample",
                                                        "Sample entfernen",
                                                    ))
                                                    .clicked()
                                                {
                                                    remove = Some(index);
                                                }
                                            }
                                        });
                                    });
                                }
                            }
                        });
                    if let Some(index) = remove {
                        pattern.lanes.remove(index);
                    }
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        let mask = u64::MAX >> (64 - pattern.bars.clamp(1, 4) * STEPS_PER_BAR);
                        let ready = pattern
                            .lanes
                            .iter()
                            .any(|lane| !lane.mute && lane.steps & mask != 0);
                        preview = ui
                            .add_enabled(
                                ready,
                                egui::Button::new(t("Preview with song", "Mit Song vorhören")),
                            )
                            .clicked();
                        if ui.button(t("Stop preview", "Vorhören stoppen")).clicked() {
                            studio.stop_sample_preview();
                        }
                        insert = ui
                            .add_enabled(
                                ready,
                                egui::Button::new(t(
                                    "Insert editable clips",
                                    "Bearbeitbare Clips einsetzen",
                                )),
                            )
                            .clicked();
                    });
                });
            });
        if !open {
            self.close(studio);
            return;
        }
        studio.set_sample_pattern(pattern);
        if let Some(path) = sample {
            studio.load_builder_sample(path);
        }
        if preview {
            studio.preview_sample_pattern(self.anchor, self.repeats, self.nudge_ms, self.own_tempo);
        }
        if insert {
            studio.insert_sample_pattern(self.anchor, self.repeats, self.nudge_ms, self.own_tempo);
        }
    }
}
