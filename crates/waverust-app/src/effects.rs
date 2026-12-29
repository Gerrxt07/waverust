use crate::{FadeSide, Studio, jobs::Job};
use std::path::PathBuf;
use std::sync::Arc;
use waverust_core::{
    Clip, ClipEffects, ClipId, TrackId,
    model::{RangeFade, SPECTRAL_WINDOW, TrackEffects},
};

pub enum EffectEdit {
    Parameters(ClipEffects),
    Normalize(f32),
    Amplify(f32),
    Silence,
}

impl Studio {
    pub fn edit_dynamics(&mut self, settings: waverust_core::model::Dynamics, drag: bool) {
        if self.pending.is_none() && settings.valid() && settings != self.session.dynamics {
            self.store_grouped_undo(
                drag.then_some(waverust_core::history::Gesture::MasterDynamics),
            );
            self.session.dynamics = settings;
            self.refresh_playing_mix();
        }
    }

    pub fn edit_track_effects(&mut self, id: TrackId, settings: TrackEffects, drag: bool) {
        if self.pending.is_some()
            || !settings.valid()
            || self
                .session
                .track(id)
                .is_none_or(|track| track.effects == settings)
        {
            return;
        }
        self.store_grouped_undo(drag.then_some(waverust_core::history::Gesture::TrackEffects(id)));
        if let Some(track) = self.session.track_mut(id) {
            track.effects = settings;
        }
        self.refresh_playing_mix();
    }

    pub fn edit_clip_effects(
        &mut self,
        id: ClipId,
        edit: EffectEdit,
        range: Option<(usize, usize)>,
    ) {
        self.edit_clip_effects_grouped(id, edit, range, None);
    }

    pub fn edit_clip_effects_grouped(
        &mut self,
        id: ClipId,
        edit: EffectEdit,
        range: Option<(usize, usize)>,
        gesture: Option<waverust_core::history::Gesture>,
    ) {
        let Some((row, _)) = self.clip_location(id) else {
            return;
        };
        let targets = self.session.tracks[row]
            .clips
            .iter()
            .filter_map(|clip| {
                if clip.path == std::path::Path::new(waverust_core::model::GENERATED_SILENCE) {
                    return None;
                }
                let target = match range {
                    Some((from, to)) => clip.slice(from, to)?,
                    None if clip.id == id => clip.clone(),
                    None => return None,
                };
                Some((clip.id, target, clip.start, clip.end()))
            })
            .collect::<Vec<_>>();
        let peak = if matches!(edit, EffectEdit::Normalize(_)) {
            targets
                .iter()
                .filter_map(|(_, clip, _, _)| {
                    let source = self.audio.get(&clip.path)?;
                    let peaks = source.extrema(clip.offset, clip.offset + clip.length);
                    Some(
                        peaks
                            .min
                            .into_iter()
                            .chain(peaks.max)
                            .map(f32::abs)
                            .fold(0.0, f32::max),
                    )
                })
                .fold(0.0, f32::max)
        } else {
            0.0
        };
        let edits = targets
            .into_iter()
            .filter_map(|(id, clip, start, end)| {
                let mut effects = clip.effects.clone();
                match &edit {
                    EffectEdit::Parameters(parameters) => effects.clone_from(parameters),
                    EffectEdit::Normalize(dbfs) if peak > 0.0 => {
                        effects.gain_db = (dbfs - 20.0 * peak.log10()).clamp(-60.0, 60.0)
                    }
                    EffectEdit::Normalize(_) => return None,
                    EffectEdit::Amplify(db) => {
                        effects.gain_db = (effects.gain_db + db).clamp(-60.0, 60.0)
                    }
                    EffectEdit::Silence => effects.silent = true,
                }
                (effects.valid() && effects != clip.effects)
                    .then(|| (id, clip.start, clip.end(), start, end, effects))
            })
            .collect::<Vec<_>>();
        if edits.is_empty() {
            return;
        }
        self.store_grouped_undo(gesture);
        for (mut id, start, end, original_start, original_end, effects) in edits {
            if start > original_start
                && let Some((right, _)) = self.session.split_clip(id, start)
            {
                id = right;
            }
            if end < original_end {
                self.session.split_clip(id, end);
            }
            if let Some(clip) = self.session.clip_mut(id) {
                if clip.effects.reversed != effects.reversed {
                    for marker in &mut clip.transients {
                        *marker = clip.length - 1 - *marker;
                    }
                    clip.transients.reverse();
                }
                clip.effects = effects;
            }
            self.selected = Some(id);
        }
        self.refresh_playing_mix();
    }

    pub fn fade_selection(&mut self, side: FadeSide) {
        let Some((from, to)) = self.range.filter(|(from, to)| from < to) else {
            return;
        };
        let Some(track) = self.track.and_then(|id| self.session.track(id)) else {
            return;
        };
        let gain_at = |frame| {
            if to - from == 1 {
                return 0.0;
            }
            let progress = (frame - from) as f32 / (to - from - 1) as f32;
            match side {
                FadeSide::In => progress,
                FadeSide::Out => 1.0 - progress,
            }
        };
        let fades: Vec<_> = track
            .clips
            .iter()
            .filter_map(|clip| {
                let start = clip.start.max(from);
                let end = clip.end().min(to);
                if start >= end || clip.effects.silent {
                    return None;
                }
                let (start_offset, first_gain, last_gain) = if clip.effects.reversed {
                    (clip.end() - end, gain_at(end - 1), gain_at(start))
                } else {
                    (start - clip.start, gain_at(start), gain_at(end - 1))
                };
                let source = clip.offset + start_offset;
                Some((
                    clip.id,
                    RangeFade {
                        start: source,
                        end: source + end - start,
                        first_gain,
                        last_gain,
                    },
                ))
            })
            .collect();
        if fades.is_empty() {
            self.set_status("Select a range that contains audio on the current track.");
            return;
        }
        self.store_undo();
        for (id, fade) in fades {
            if let Some(clip) = self.session.clip_mut(id) {
                clip.range_fades.push(fade);
            }
        }
        self.refresh_playing_mix();
        self.set_status(match side {
            FadeSide::In => "Applied fade in to selection",
            FadeSide::Out => "Applied fade out to selection",
        });
    }

    pub fn generate_silence(&mut self) {
        let Some((from, to)) = self.range else { return };
        if from >= to || to > waverust_core::MAX_FRAMES {
            return;
        }
        let row = self
            .session
            .tracks
            .iter()
            .position(|track| Some(track.id) == self.track)
            .unwrap_or(self.session.tracks.len());
        self.store_undo();
        let mut clip = Clip::new(
            waverust_core::model::GENERATED_SILENCE.into(),
            from,
            0,
            to - from,
        );
        clip.effects.silent = true;
        self.insert_clip_at_row(clip, row, from);
        self.update_mix();
    }

    pub fn crossfade_clip(&mut self, id: ClipId) {
        let Some((row, _)) = self.clip_location(id) else {
            return;
        };
        let pair = if self.group.len() == 2 && self.group.contains(&id) {
            self.group
                .iter()
                .filter_map(|&id| self.clip(id))
                .collect::<Vec<_>>()
        } else {
            let Some(clip) = self.clip(id) else { return };
            let other = self.session.tracks[row]
                .clips
                .iter()
                .filter(|other| {
                    other.start < clip.start
                        && other.end() <= clip.end()
                        && other.end() > clip.start
                        && !other.effects.silent
                })
                .max_by_key(|other| other.start);
            other.map_or_else(Vec::new, |other| vec![other, clip])
        };
        let [a, b] = pair.as_slice() else {
            self.set_status("Shift-select two overlapping clips to crossfade across tracks.");
            return;
        };
        let (first, second) = if a.start < b.start { (a, b) } else { (b, a) };
        if first.start == second.start
            || first.end() <= second.start
            || first.end() > second.end()
            || first.effects.silent
            || second.effects.silent
        {
            self.set_status("Overlap the end of one audio clip with the start of the other.");
            return;
        }
        let frames = first.end() - second.start;
        let (first, second) = (first.id, second.id);
        self.store_undo();
        if let Some(clip) = self.session.clip_mut(first) {
            clip.fade_out = frames;
        }
        if let Some(clip) = self.session.clip_mut(second) {
            clip.fade_in = frames;
        }
        self.refresh_playing_mix();
        self.set_status("Crossfade added");
    }

    /// Prepare editable clip media in the background without an export dialog.
    pub fn stretch_clip(&mut self, id: ClipId, percent: f64, semitones: f64) {
        self.transform_clip(id, percent, semitones, None);
    }
    pub fn warp_clip(&mut self, id: ClipId, markers: Vec<waverust_core::model::WarpMarker>) {
        let Some(clip) = self.clip(id) else {
            return;
        };
        let source_length = clip
            .stretch
            .as_ref()
            .map_or(clip.length, |source| source.length);
        let semitones = clip.stretch.as_ref().map_or(0.0, |source| source.semitones);
        self.transform_clip(
            id,
            clip.length as f64 / source_length as f64 * 100.0,
            semitones,
            Some(markers),
        );
    }
    fn transform_clip(
        &mut self,
        id: ClipId,
        percent: f64,
        semitones: f64,
        warp: Option<Vec<waverust_core::model::WarpMarker>>,
    ) {
        if self.pending.is_some()
            || !(25.0..=400.0).contains(&percent)
            || !(-12.0..=12.0).contains(&semitones)
        {
            return;
        }
        let Some(original) = self.clip(id).cloned() else {
            return;
        };
        let mut parameters =
            original
                .stretch
                .clone()
                .unwrap_or(waverust_core::model::StretchSource {
                    warp: Vec::new(),
                    path: original.path.clone(),
                    offset: original.offset,
                    length: original.length,
                    semitones: 0.0,
                });
        parameters.semitones = semitones;
        let length = (parameters.length as f64 * percent / 100.0).round() as usize;
        if length == 0 || length > waverust_core::MAX_FRAMES.saturating_sub(original.start) {
            self.set_status("Stretch exceeds the timeline limit");
            return;
        }
        if let Some(markers) = warp {
            parameters.warp = markers;
        } else if original.length != length {
            for marker in &mut parameters.warp {
                marker.target =
                    (marker.target as u64 * length as u64 / original.length as u64) as usize;
            }
        }
        if !waverust_core::model::valid_warp(&parameters.warp, parameters.length, length) {
            self.set_status(
                "Warp markers must stay ordered with segment ratios between 25% and 400%",
            );
            return;
        }
        let remaining = waverust_storage::MAX_PROJECT_AUDIO
            .saturating_sub(self.audio.values().map(|file| file.len()).sum());
        if length > remaining {
            self.set_status("Rendered source would exceed the project's audio limit");
            return;
        }
        let Some(audio) = self.audio.get(&parameters.path).cloned() else {
            return;
        };
        let directory = self
            .path
            .as_ref()
            .map(|path| path.with_extension("wave.audio"))
            .or_else(|| {
                waverust_storage::preferences_path()
                    .map(|path| path.with_file_name("Generated Audio"))
            });
        let Some(directory) = directory else {
            self.set_status("Save your project before processing audio.");
            return;
        };
        self.controlled_job("Preparing stretch and pitch…", move |progress| {
            let mut done = 0;
            let (source, audio) =
                waverust_storage::codec::prepare_managed_source(&directory, length, |write| {
                    let markers = if parameters.warp.is_empty() {
                        vec![
                            waverust_core::model::WarpMarker {
                                source: 0,
                                target: 0,
                            },
                            waverust_core::model::WarpMarker {
                                source: parameters.length,
                                target: length,
                            },
                        ]
                    } else {
                        parameters.warp.clone()
                    };
                    for pair in markers.windows(2) {
                        waverust_dsp::stretch::render(
                            &audio,
                            parameters.offset + pair[0].source..parameters.offset + pair[1].source,
                            pair[1].target - pair[0].target,
                            2.0_f64.powf(semitones / 12.0),
                            |frames| {
                                write(frames)?;
                                done += frames.len();
                                progress.report(done, length)
                            },
                        )?;
                    }
                    Ok(())
                })?;
            Ok(Job::ClipStretched {
                original,
                parameters,
                source,
                audio: Arc::new(audio),
            })
        });
    }

    /// Render source audio into a new WAV, keeping the original available for undo.
    pub fn render_clip(&mut self, id: ClipId, length: usize, semitones: f64, path: PathBuf) {
        let Some(clip) = self.clip(id).cloned() else {
            return;
        };
        let Some(source) = self.audio.get(&clip.path).cloned() else {
            return;
        };
        let ratio = length as f64 / clip.length as f64;
        if !(0.25..=4.0).contains(&ratio)
            || !(-12.0..=12.0).contains(&semitones)
            || length > waverust_core::MAX_FRAMES - clip.start
        {
            self.set_status("Keep duration between 25% and 400% and within the timeline, and pitch within ±12 semitones.");
            return;
        }
        if length == clip.length && semitones == 0.0 {
            self.set_status("Length and pitch are unchanged");
            return;
        }
        let remaining = waverust_storage::MAX_PROJECT_AUDIO
            .saturating_sub(self.audio.values().map(|file| file.len()).sum());
        if length > remaining {
            self.set_status("Rendered source would exceed the project's audio limit");
            return;
        }
        if self.audio.contains_key(&path) || path.exists() {
            self.set_status("Choose a new WAV filename for the rendered clip");
            return;
        }
        self.controlled_job("Rendering stretch and pitch…", move |progress| {
            let pitch = 2.0_f64.powf(semitones / 12.0);
            let mut done = 0;
            let (wav, audio) = waverust_storage::codec::prepare_source(&path, length, |write| {
                waverust_dsp::stretch::render(
                    &source,
                    clip.offset..clip.offset + clip.length,
                    length,
                    pitch,
                    |frames| {
                        write(frames)?;
                        done += frames.len();
                        progress.report(done, length)
                    },
                )
            })?;
            Ok(Job::ClipRendered {
                original: clip,
                path,
                wav,
                audio: Arc::new(audio),
            })
        });
    }

    pub fn capture_noise_profile(&self, id: ClipId) -> Option<Vec<f32>> {
        let (from, to) = self.range?;
        let clip = self.clip(id)?.slice(from, to)?;
        let count = clip.length.min(waverust_core::SAMPLE_RATE as usize * 10);
        if count < SPECTRAL_WINDOW {
            return None;
        }
        let frames = self
            .audio
            .get(&clip.path)?
            .read_range(clip.offset..clip.offset + count)
            .ok()?;
        Some(waverust_dsp::spectral::Spectral::default().profile(&frames))
    }
}
