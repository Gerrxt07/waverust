use crate::widgets::fader;
use eframe::egui;
use waverust_app::{Studio, effects::EffectEdit};
use waverust_core::history::Gesture;
use waverust_core::{
    ClipId,
    model::{Dynamics, TrackEffects},
};

#[derive(Clone)]
struct Editor {
    target_dbfs: f32,
    delta_db: f32,
    profile: Vec<f32>,
    stretch_percent: f64,
    semitones: f64,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            target_dbfs: -1.0,
            delta_db: 0.0,
            profile: Vec::new(),
            stretch_percent: 100.0,
            semitones: 0.0,
        }
    }
}

pub fn menu(ui: &mut egui::Ui, studio: &mut Studio, id: ClipId) {
    let Some(clip) = studio.clip(id) else { return };
    if clip.path == std::path::Path::new(waverust_core::model::GENERATED_SILENCE) {
        ui.label("Generated silence");
        return;
    }
    let mut effects = clip.effects.clone();
    let source_length = clip.length;
    let editor_id = ui.id().with(id);
    let mut editor = ui
        .data_mut(|data| data.remove_temp::<Editor>(editor_id))
        .unwrap_or_default();
    {
        ui.label("Changes are audible during playback");
        let gain = fader(
            ui,
            true,
            egui::Slider::new(&mut effects.gain_db, -60.0..=60.0)
                .suffix(" dB")
                .text("Clip gain"),
        );
        let mut changed = gain.changed();
        let mut gesture = (gain.dragged() || gain.drag_stopped()).then_some(Gesture::ClipGain(id));
        changed |= ui.checkbox(&mut effects.reversed, "Reverse").changed();
        changed |= ui.checkbox(&mut effects.silent, "Silence").changed();
        changed |= ui
            .checkbox(&mut effects.logarithmic_fades, "Logarithmic fades")
            .changed();
        if ui
            .add_enabled(
                studio.range.is_some(),
                egui::Button::new("Capture noise from selection"),
            )
            .clicked()
        {
            if let Some(profile) = studio.capture_noise_profile(id) {
                editor.profile = profile;
            } else {
                studio.set_status("Select at least 22 ms of noise within the source clip.");
            }
        }
        if !editor.profile.is_empty() && ui.button("Use captured noise profile").clicked() {
            effects.noise_profile.clone_from(&editor.profile);
            effects.noise_strength = 0.5;
            changed = true;
        }
        if !effects.noise_profile.is_empty() {
            let noise = fader(
                ui,
                true,
                egui::Slider::new(&mut effects.noise_strength, 0.0..=1.0).text("Noise reduction"),
            );
            if noise.changed() {
                changed = true;
                gesture =
                    (noise.dragged() || noise.drag_stopped()).then_some(Gesture::ClipNoise(id));
            }
            ui.collapsing("Noise spectrum", |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(180.0, 56.0), egui::Sense::hover());
                let peak = effects
                    .noise_profile
                    .iter()
                    .copied()
                    .fold(0.0, f32::max)
                    .max(f32::MIN_POSITIVE);
                let width = rect.width() / effects.noise_profile.len() as f32;
                for (i, power) in effects.noise_profile.iter().enumerate() {
                    let x = rect.left() + width * i as f32;
                    let level = ((power / peak).log10() / 6.0 + 1.0).clamp(0.0, 1.0);
                    ui.painter().line_segment(
                        [
                            egui::pos2(x, rect.bottom()),
                            egui::pos2(x, rect.bottom() - level * rect.height()),
                        ],
                        egui::Stroke::new(1.0_f32, ui.visuals().selection.stroke.color),
                    );
                }
            });
        }
        ui.collapsing("3-band EQ", |ui| {
            for (index, (db, label)) in effects
                .eq_db
                .iter_mut()
                .zip(["Low", "Mid", "High"])
                .enumerate()
            {
                let band = eq_fader(ui, db, label);
                if band.changed() {
                    changed = true;
                    gesture = (band.dragged() || band.drag_stopped())
                        .then_some(Gesture::ClipEq(id, index));
                }
            }
        });
        if changed {
            studio.edit_clip_effects_grouped(id, EffectEdit::Parameters(effects), None, gesture);
        }
        if ui
            .button("Crossfade")
            .on_hover_text("Shift-select two overlapping clips to crossfade across tracks. With one clip selected, use the previous overlap on its track.")
            .clicked()
        {
            studio.crossfade_clip(id);
        }
        ui.separator();
        ui.collapsing("Stretch and pitch", |ui| {
            ui.add(
                egui::DragValue::new(&mut editor.stretch_percent)
                    .range(25.0..=400.0)
                    .fixed_decimals(4)
                    .speed(0.01)
                    .suffix(" % length"),
            );
            ui.add(
                egui::DragValue::new(&mut editor.semitones)
                    .range(-12.0..=12.0)
                    .speed(0.1)
                    .suffix(" semitones"),
            );
            let length = (source_length as f64 * editor.stretch_percent / 100.0)
                .round()
                .max(1.0) as usize;
            ui.label(format!(
                "{:.3} s",
                length as f64 / f64::from(waverust_core::SAMPLE_RATE)
            ));
            if ui.button("Render to new WAV…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_title("Save rendered clip")
                    .set_file_name("Rendered clip.wav")
                    .add_filter("WAV audio", &["wav"])
                    .save_file()
            {
                let path = if path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
                {
                    path
                } else {
                    path.with_extension("wav")
                };
                studio.render_clip(id, length, editor.semitones, path);
                editor.stretch_percent = 100.0;
                editor.semitones = 0.0;
                ui.close();
            }
        });
        ui.separator();
        let range = studio.range;
        ui.label(if range.is_some() {
            "Selected range"
        } else {
            "Entire clip"
        });
        fader(
            ui,
            true,
            egui::Slider::new(&mut editor.target_dbfs, -30.0..=0.0).suffix(" dBFS"),
        );
        if ui.button("Normalize peak").clicked() {
            studio.edit_clip_effects(id, EffectEdit::Normalize(editor.target_dbfs), range);
        }
        fader(
            ui,
            true,
            egui::Slider::new(&mut editor.delta_db, -24.0..=24.0).suffix(" dB"),
        );
        if ui.button("Apply gain change").clicked() {
            studio.edit_clip_effects(id, EffectEdit::Amplify(editor.delta_db), range);
        }
        if ui.button("Silence range").clicked() {
            studio.edit_clip_effects(id, EffectEdit::Silence, range);
        }
    }
    ui.data_mut(|data| data.insert_temp(editor_id, editor));
}

pub fn dynamics_controls(ui: &mut egui::Ui, settings: &mut Dynamics) -> bool {
    ui.checkbox(&mut settings.compressor, "Compressor");
    let mut drag = false;
    ui.add_enabled_ui(settings.compressor, |ui| {
        let threshold = fader(
            ui,
            true,
            egui::Slider::new(&mut settings.threshold_db, -60.0..=0.0)
                .text("Threshold")
                .suffix(" dBFS"),
        );
        let ratio = fader(
            ui,
            true,
            egui::Slider::new(&mut settings.ratio, 1.0..=20.0)
                .text("Ratio")
                .suffix(":1"),
        );
        drag |= threshold.dragged()
            || threshold.drag_stopped()
            || ratio.dragged()
            || ratio.drag_stopped();
    });
    ui.separator();
    ui.checkbox(&mut settings.limiter, "Limiter");
    let ceiling = fader(
        ui,
        settings.limiter,
        egui::Slider::new(&mut settings.ceiling_db, -12.0..=0.0)
            .text("Ceiling")
            .suffix(" dBFS"),
    );
    drag |= ceiling.dragged() || ceiling.drag_stopped();
    drag
}

pub fn track_menu(ui: &mut egui::Ui, effects: &mut TrackEffects) -> bool {
    let mut drag = false;
    ui.menu_button("3-band EQ", |ui| {
        for (db, label) in effects.eq_db.iter_mut().zip(["Low", "Mid", "High"]) {
            let band = eq_fader(ui, db, label);
            drag |= band.dragged() || band.drag_stopped();
        }
    });
    ui.menu_button("Dynamics", |ui| {
        drag |= dynamics_controls(ui, &mut effects.dynamics);
    });
    drag
}

fn eq_fader(ui: &mut egui::Ui, db: &mut f32, label: &str) -> egui::Response {
    fader(
        ui,
        true,
        egui::Slider::new(db, -18.0..=18.0)
            .suffix(" dB")
            .text(label),
    )
}
