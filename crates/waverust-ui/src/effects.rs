use crate::locale::text as tr;
use crate::widgets::fader;
use eframe::egui;
use waverust_app::{FadeSide, Studio, effects::EffectEdit};
use waverust_core::history::Gesture;
use waverust_core::{
    ClipId, TrackId,
    model::{Dynamics, TrackEffects},
};

const PANEL_ID: &str = "track_effects_panel";

#[derive(Clone, Copy)]
struct Panel {
    track: TrackId,
    clip_tab: bool,
    clip: Option<ClipId>,
}

pub fn active_track(ctx: &egui::Context) -> Option<TrackId> {
    ctx.data(|data| data.get_temp::<Panel>(egui::Id::new(PANEL_ID)))
        .map(|panel| panel.track)
}

pub fn toggle(ctx: &egui::Context, track: TrackId) {
    ctx.data_mut(|data| {
        let id = egui::Id::new(PANEL_ID);
        let previous = data.get_temp::<Panel>(id);
        if previous.is_none_or(|panel| panel.track != track) {
            data.insert_temp(
                id,
                Panel {
                    track,
                    clip_tab: false,
                    clip: None,
                },
            );
        } else {
            data.remove::<Panel>(id);
        }
    });
}

pub fn open_clip(ctx: &egui::Context, track: TrackId, clip: ClipId) {
    ctx.data_mut(|data| {
        data.insert_temp(
            egui::Id::new(PANEL_ID),
            Panel {
                track,
                clip_tab: true,
                clip: Some(clip),
            },
        )
    });
}

pub fn close(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<Panel>(egui::Id::new(PANEL_ID)));
}

pub fn show(ctx: &egui::Context, studio: &mut Studio) {
    let id = egui::Id::new(PANEL_ID);
    let Some(mut panel) = ctx.data(|data| data.get_temp::<Panel>(id)) else {
        return;
    };
    let Some(track) = studio.session.track(panel.track) else {
        close(ctx);
        return;
    };
    let mut effects = track.effects;
    let mut open = true;
    egui::Window::new(format!(
        "{} · {}",
        crate::locale::translate(studio.preferences.language, "Effects"),
        track.name
    ))
    .id(id)
    .open(&mut open)
    .collapsible(false)
    .default_pos(egui::pos2(crate::theme::TRACK_HEADER_W + 8.0, 120.0))
    .default_width(345.0)
    .default_height(345.0)
    .vscroll(true)
    .show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut panel.clip_tab, false, tr(ui, "Track"));
            ui.selectable_value(&mut panel.clip_tab, true, "Clip");
        });
        ui.separator();
        ui.add_enabled_ui(studio.pending.is_none(), |ui| {
            if panel.clip_tab {
                clip_panel(ui, studio, &mut panel);
            } else {
                let drag = track_controls(ui, &mut effects);
                studio.edit_track_effects(panel.track, effects, drag);
                crate::vst::panel(ui, studio, panel.track);
            }
        });
    });
    if open {
        ctx.data_mut(|data| data.insert_temp(id, panel));
    } else {
        close(ctx);
    }
}

fn clip_panel(ui: &mut egui::Ui, studio: &mut Studio, panel: &mut Panel) {
    let range = (studio.track == Some(panel.track))
        .then_some(studio.range)
        .flatten();
    let Some(track) = studio.session.track(panel.track) else {
        return;
    };
    let clips = &track.clips;
    let selected = panel.clip.or(studio.selected);
    let selected = selected
        .and_then(|id| clips.iter().find(|clip| clip.id == id))
        .or_else(|| {
            let (from, to) = range?;
            clips
                .iter()
                .find(|clip| clip.start < to && clip.end() > from)
        })
        .or_else(|| clips.first());
    if let Some(selected) = selected {
        let mut clip_id = selected.id;
        egui::ComboBox::from_id_salt(("effects_clip", panel.track))
            .selected_text(selected.display_name())
            .show_ui(ui, |ui| {
                for clip in clips {
                    ui.selectable_value(&mut clip_id, clip.id, clip.display_name());
                }
            });
        if clip_id != selected.id {
            panel.clip = Some(clip_id);
        }
        ui.push_id(clip_id, |ui| clip_controls(ui, studio, clip_id, range));
    } else {
        ui.label(tr(ui, "This track has no clips."));
    }
    if range.is_some() {
        ui.separator();
        ui.heading(tr(ui, "Timeline selection"));
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr(ui, "Fade in")).clicked() {
                studio.fade_selection(FadeSide::In);
            }
            if ui.button(tr(ui, "Fade out")).clicked() {
                studio.fade_selection(FadeSide::Out);
            }
            if ui.button(tr(ui, "Insert silent clip")).clicked() {
                studio.generate_silence();
            }
        });
    }
}

#[derive(Clone)]
struct Editor {
    target_dbfs: f32,
    delta_db: f32,
    profile: Vec<f32>,
    stretch_percent: f64,
    semitones: f64,
    threshold: f32,
    distance_ms: usize,
    mute_source: bool,
    warp: Vec<waverust_core::model::WarpMarker>,
    media: Option<std::path::PathBuf>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            target_dbfs: -1.0,
            delta_db: 0.0,
            profile: Vec::new(),
            stretch_percent: 100.0,
            semitones: 0.0,
            threshold: 0.25,
            distance_ms: 120,
            mute_source: false,
            warp: Vec::new(),
            media: None,
        }
    }
}

fn clip_controls(
    ui: &mut egui::Ui,
    studio: &mut Studio,
    id: ClipId,
    range: Option<(usize, usize)>,
) {
    let Some(clip) = studio.clip(id) else { return };
    if clip.path == std::path::Path::new(waverust_core::model::GENERATED_SILENCE) {
        ui.label(tr(ui, "Generated silence"));
        return;
    }
    let mut effects = clip.effects.clone();
    let language = studio.preferences.language;
    let mut phase_gesture = None;
    ui.horizontal(|ui| {
        let mut inverted = effects.invert_left && effects.invert_right;
        if ui
            .checkbox(
                &mut inverted,
                language.text("Invert polarity", "Polarität umkehren"),
            )
            .changed()
        {
            effects.invert_left = inverted;
            effects.invert_right = inverted;
        }
        ui.checkbox(&mut effects.invert_left, "Ø L");
        ui.checkbox(&mut effects.invert_right, "Ø R");
    });
    ui.horizontal(|ui| {
        ui.label(language.text("Phase alignment", "Phasenabgleich"));
        for (index, label) in ["L", "R"].into_iter().enumerate() {
            let response = ui.add(
                egui::DragValue::new(&mut effects.phase_delay[index])
                    .range(-2048..=2048)
                    .prefix(format!("{label} "))
                    .suffix(" smp"),
            );
            if response.dragged() || response.drag_stopped() {
                phase_gesture = Some(Gesture::ClipPhase(id, index));
            }
        }
    });
    let source_length = clip
        .stretch
        .as_ref()
        .map_or(clip.length, |source| source.length);
    let stretch_percent = clip.length as f64 / source_length as f64 * 100.0;
    let pitch = clip.stretch.as_ref().map_or(0.0, |source| source.semitones);
    let media = clip.path.clone();
    let editor_id = ui.id().with(id);
    let mut editor = ui
        .data_mut(|data| data.remove_temp::<Editor>(editor_id))
        .unwrap_or(Editor {
            stretch_percent,
            semitones: pitch,
            ..Editor::default()
        });
    if editor.media.as_ref() != Some(&media) {
        editor.media = Some(media);
        editor.warp.clear();
        editor.stretch_percent = stretch_percent;
        editor.semitones = pitch;
    }
    {
        let gain = fader(
            ui,
            true,
            egui::Slider::new(&mut effects.gain_db, -60.0..=60.0)
                .suffix(" dB")
                .text(tr(ui, "Clip gain")),
        );
        let mut changed = gain.changed();
        let mut gesture = phase_gesture
            .or_else(|| (gain.dragged() || gain.drag_stopped()).then_some(Gesture::ClipGain(id)));
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .checkbox(&mut effects.reversed, tr(ui, "Reverse"))
                .changed();
            changed |= ui
                .checkbox(&mut effects.silent, tr(ui, "Silence"))
                .changed();
            changed |= ui
                .checkbox(&mut effects.logarithmic_fades, tr(ui, "Logarithmic fades"))
                .changed();
        });
        ui.collapsing(tr(ui, "3-band EQ"), |ui| {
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
        ui.collapsing(tr(ui, "Noise reduction"), |ui| {
            if ui
                .add_enabled(
                    range.is_some(),
                    egui::Button::new(tr(ui, "Capture noise from selection")),
                )
                .clicked()
            {
                if let Some(profile) = studio.capture_noise_profile(id) {
                    editor.profile = profile;
                } else {
                    studio.set_status("Select at least 22 ms of noise within the source clip.");
                }
            }
            if !editor.profile.is_empty()
                && ui.button(tr(ui, "Use captured noise profile")).clicked()
            {
                effects.noise_profile.clone_from(&editor.profile);
                effects.noise_strength = 0.5;
                changed = true;
            }
            if !effects.noise_profile.is_empty() {
                let noise = fader(
                    ui,
                    true,
                    egui::Slider::new(&mut effects.noise_strength, 0.0..=1.0)
                        .text(tr(ui, "Noise reduction")),
                );
                if noise.changed() {
                    changed = true;
                    gesture =
                        (noise.dragged() || noise.drag_stopped()).then_some(Gesture::ClipNoise(id));
                }
                ui.collapsing(tr(ui, "Noise spectrum"), |ui| {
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
        });
        if changed || studio.clip(id).is_some_and(|clip| clip.effects != effects) {
            studio.edit_clip_effects_grouped(id, EffectEdit::Parameters(effects), None, gesture);
        }
        if ui
            .button(tr(ui, "Crossfade"))
            .on_hover_text(tr(ui, "Shift-select two overlapping clips to crossfade across tracks. With one clip selected, use the previous overlap on its track."))
            .clicked()
        {
            studio.crossfade_clip(id);
        }
        ui.separator();
        ui.collapsing(studio.preferences.language.text("Transients and kick replacement", "Transienten und Kick-Ersatz"), |ui| {
            let lang = studio.preferences.language;
            ui.add(egui::Slider::new(&mut editor.threshold, 0.05..=0.9).text(lang.text("Threshold", "Schwellwert")));
            ui.add(egui::DragValue::new(&mut editor.distance_ms).range(20..=2000).suffix(" ms"));
            if ui.checkbox(&mut studio.preferences.snap_to_transients, lang.text("Snap to transients", "An Transienten einrasten")).changed() { studio.persist_preferences(); }
            if ui.button(lang.text("Analyze transients", "Transienten analysieren")).clicked() { studio.analyze_transients(id, false, editor.threshold, editor.distance_ms); }
            if ui.button(lang.text("Analyze kick hits", "Kick-Anschläge analysieren")).clicked() { studio.analyze_transients(id, true, editor.threshold, editor.distance_ms); }
            let count = studio.clip(id).map_or(0, |clip| clip.transients.len());
            ui.label(format!("{count} {}", lang.text("markers", "Marker")));
            ui.checkbox(&mut editor.mute_source, lang.text("Mute entire source clip", "Gesamten Quellclip stummschalten"));
            ui.label(lang.text("Triggers a new sample track at the markers. Use an isolated kick source for full replacement.", "Setzt eine neue Sample-Spur an den Markern. Für vollständigen Ersatz eine isolierte Kick-Quelle nutzen."));
            if ui.add_enabled(count > 0, egui::Button::new(lang.text("Choose replacement kick…", "Ersatz-Kick wählen…"))).clicked()
                && let Some(path) = rfd::FileDialog::new().add_filter("Audio", waverust_storage::EXTENSIONS).pick_file() { studio.replace_kicks(id, path, editor.mute_source); }
        });
        ui.collapsing(studio.preferences.language.text("Warp markers", "Warp-Marker"), |ui| {
            let lang = studio.preferences.language;
            if editor.warp.is_empty() {
                editor.warp = studio.clip(id).and_then(|clip| clip.stretch.as_ref()).map(|source| source.warp.clone()).filter(|markers| !markers.is_empty()).unwrap_or_else(|| vec![
                    waverust_core::model::WarpMarker { source: 0, target: 0 },
                    waverust_core::model::WarpMarker { source: source_length, target: studio.clip(id).map_or(source_length, |clip| clip.length) },
                ]);
            }
            ui.label(lang.text("Place the playhead inside the clip, add an anchor and move its target time. Apply to hear the warp.", "Abspielkopf im Clip setzen, Anker hinzufügen und dessen Zielzeit ändern. Anwenden macht den Warp hörbar."));
            if ui.button(lang.text("Add at playhead", "Am Abspielkopf hinzufügen")).clicked() && editor.warp.len() < 64
                && let Some(clip) = studio.clip(id) && studio.cursor > clip.start && studio.cursor < clip.end() {
                    let target = if clip.effects.reversed { clip.end() - studio.cursor } else { studio.cursor - clip.start };
                    if let Some(index) = editor.warp.windows(2).position(|pair| pair[0].target < target && target < pair[1].target) {
                        let a = &editor.warp[index]; let b = &editor.warp[index+1];
                        let source = a.source + ((target-a.target) as u64*(b.source-a.source) as u64/(b.target-a.target) as u64) as usize;
                        if source > a.source && source < b.source { editor.warp.insert(index+1, waverust_core::model::WarpMarker { source, target }); }
                    }
            }
            let mut remove = None;
            for index in 1..editor.warp.len().saturating_sub(1) {
                let from = editor.warp[index-1].target+1;
                let to = editor.warp[index+1].target-1;
                let source = editor.warp[index].source;
                ui.horizontal(|ui| {
                    ui.label(format!("{:.3} s →", source as f64 / f64::from(waverust_core::SAMPLE_RATE)));
                    let mut seconds = editor.warp[index].target as f64/f64::from(waverust_core::SAMPLE_RATE);
                    if ui.add(egui::DragValue::new(&mut seconds).range(from as f64/f64::from(waverust_core::SAMPLE_RATE)..=to as f64/f64::from(waverust_core::SAMPLE_RATE)).speed(0.001).suffix(" s")).changed() { editor.warp[index].target = (seconds*f64::from(waverust_core::SAMPLE_RATE)).round() as usize; }
                    if ui.small_button("×").clicked() { remove = Some(index); }
                });
            }
            if let Some(index) = remove { editor.warp.remove(index); }
            if ui.button(lang.text("Apply warp", "Warp anwenden")).clicked() { studio.warp_clip(id, editor.warp.clone()); }
            if ui.button(lang.text("Reset markers", "Marker zurücksetzen")).clicked() {
                editor.warp = vec![waverust_core::model::WarpMarker { source: 0, target: 0 }, waverust_core::model::WarpMarker { source: source_length, target: studio.clip(id).map_or(source_length,|clip| clip.length) }];
            }
        });
        ui.collapsing(tr(ui, "Stretch and pitch"), |ui| {
            ui.label(studio.preferences.language.text(
                "Prepared in the background; no export required.",
                "Wird im Hintergrund vorbereitet; kein Export nötig.",
            ));
            if ui
                .button(
                    studio
                        .preferences
                        .language
                        .text("Use current values", "Aktuelle Werte laden"),
                )
                .clicked()
            {
                editor.stretch_percent = stretch_percent;
                editor.semitones = pitch;
            }
            ui.add(
                egui::DragValue::new(&mut editor.stretch_percent)
                    .range(25.0..=400.0)
                    .fixed_decimals(4)
                    .speed(0.01)
                    .suffix(tr(ui, " % length")),
            );
            ui.add(
                egui::DragValue::new(&mut editor.semitones)
                    .range(-12.0..=12.0)
                    .speed(0.1)
                    .suffix(tr(ui, " semitones")),
            );
            let length = (source_length as f64 * editor.stretch_percent / 100.0)
                .round()
                .max(1.0) as usize;
            ui.label(format!(
                "{:.3} s",
                length as f64 / f64::from(waverust_core::SAMPLE_RATE)
            ));
            if ui
                .add_enabled(
                    studio.pending.is_none(),
                    egui::Button::new(
                        studio
                            .preferences
                            .language
                            .text("Apply to clip", "Auf Clip anwenden"),
                    ),
                )
                .clicked()
            {
                studio.stretch_clip(id, editor.stretch_percent, editor.semitones);
            }
            if ui.button(tr(ui, "Render to new WAV…")).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_title(tr(ui, "Save rendered clip"))
                    .set_file_name(tr(ui, "Rendered clip.wav"))
                    .add_filter(tr(ui, "WAV audio"), &["wav"])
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
            }
        });
        ui.separator();
        ui.label(tr(
            ui,
            if range.is_some() {
                "Selected range on this track"
            } else {
                "Entire clip"
            },
        ));
        fader(
            ui,
            true,
            egui::Slider::new(&mut editor.target_dbfs, -30.0..=0.0).suffix(" dBFS"),
        );
        if ui.button(tr(ui, "Normalize peak")).clicked() {
            studio.edit_clip_effects(id, EffectEdit::Normalize(editor.target_dbfs), range);
        }
        fader(
            ui,
            true,
            egui::Slider::new(&mut editor.delta_db, -24.0..=24.0).suffix(" dB"),
        );
        if ui.button(tr(ui, "Apply gain change")).clicked() {
            studio.edit_clip_effects(id, EffectEdit::Amplify(editor.delta_db), range);
        }
        if ui
            .button(tr(
                ui,
                if range.is_some() {
                    "Silence range"
                } else {
                    "Silence clip"
                },
            ))
            .clicked()
        {
            studio.edit_clip_effects(id, EffectEdit::Silence, range);
        }
    }
    ui.data_mut(|data| data.insert_temp(editor_id, editor));
}

pub fn dynamics_controls(ui: &mut egui::Ui, settings: &mut Dynamics) -> bool {
    ui.checkbox(&mut settings.compressor, tr(ui, "Compressor"));
    let mut drag = false;
    ui.add_enabled_ui(settings.compressor, |ui| {
        let threshold = fader(
            ui,
            true,
            egui::Slider::new(&mut settings.threshold_db, -60.0..=0.0)
                .text(tr(ui, "Threshold"))
                .suffix(" dBFS"),
        );
        let ratio = fader(
            ui,
            true,
            egui::Slider::new(&mut settings.ratio, 1.0..=20.0)
                .text(tr(ui, "Ratio"))
                .suffix(":1"),
        );
        drag |= threshold.dragged()
            || threshold.drag_stopped()
            || ratio.dragged()
            || ratio.drag_stopped();
    });
    ui.separator();
    ui.checkbox(&mut settings.limiter, tr(ui, "Limiter"));
    let ceiling = fader(
        ui,
        settings.limiter,
        egui::Slider::new(&mut settings.ceiling_db, -12.0..=0.0)
            .text(tr(ui, "Ceiling"))
            .suffix(" dBFS"),
    );
    drag |= ceiling.dragged() || ceiling.drag_stopped();
    drag
}

fn track_controls(ui: &mut egui::Ui, effects: &mut TrackEffects) -> bool {
    let mut drag = false;
    egui::CollapsingHeader::new(tr(ui, "3-band EQ"))
        .default_open(true)
        .show(ui, |ui| {
            for (db, label) in effects.eq_db.iter_mut().zip(["Low", "Mid", "High"]) {
                let band = eq_fader(ui, db, label);
                drag |= band.dragged() || band.drag_stopped();
            }
        });
    ui.separator();
    egui::CollapsingHeader::new(tr(ui, "Dynamics"))
        .default_open(true)
        .show(ui, |ui| {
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
            .text(tr(ui, label)),
    )
}
