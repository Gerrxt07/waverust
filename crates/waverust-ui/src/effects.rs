use eframe::egui;
use waverust_app::{Studio, effects::EffectEdit};
use waverust_core::ClipId;
use waverust_core::history::Gesture;

#[derive(Clone)]
struct Editor {
    target_dbfs: f32,
    delta_db: f32,
    profile: Vec<f32>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            target_dbfs: -1.0,
            delta_db: 0.0,
            profile: Vec::new(),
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
    let mut editor = ui
        .data_mut(|data| data.remove_temp::<Editor>(ui.id()))
        .unwrap_or_default();
    {
        ui.label("Changes are audible during playback");
        let gain = ui.add(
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
            let noise = ui.add(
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
        if changed {
            studio.edit_clip_effects_grouped(id, EffectEdit::Parameters(effects), None, gesture);
        }
        if ui
            .button("Crossfade with previous clip")
            .on_hover_text("Move the clips to adjust the overlap, or drag their fade handles.")
            .clicked()
        {
            studio.crossfade_clip(id);
        }
        ui.separator();
        let range = studio.range;
        ui.label(if range.is_some() {
            "Selected range"
        } else {
            "Entire clip"
        });
        ui.add(egui::Slider::new(&mut editor.target_dbfs, -30.0..=0.0).suffix(" dBFS"));
        if ui.button("Normalize peak").clicked() {
            studio.edit_clip_effects(id, EffectEdit::Normalize(editor.target_dbfs), range);
        }
        ui.add(egui::Slider::new(&mut editor.delta_db, -24.0..=24.0).suffix(" dB"));
        if ui.button("Apply gain change").clicked() {
            studio.edit_clip_effects(id, EffectEdit::Amplify(editor.delta_db), range);
        }
        if ui.button("Silence range").clicked() {
            studio.edit_clip_effects(id, EffectEdit::Silence, range);
        }
    }
    ui.data_mut(|data| data.insert_temp(ui.id(), editor));
}
