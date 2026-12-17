use crate::Studio;
use waverust_core::{Clip, ClipEffects, ClipId, model::SPECTRAL_WINDOW};

pub enum EffectEdit {
    Parameters(ClipEffects),
    Normalize(f32),
    Amplify(f32),
    Silence,
}

impl Studio {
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
                clip.effects = effects;
            }
            self.selected = Some(id);
        }
        self.refresh_playing_mix();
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
        let Some((row, index)) = self.clip_location(id) else {
            return;
        };
        let track = &self.session.tracks[row];
        let clip = &track.clips[index];
        let other = track
            .clips
            .iter()
            .filter(|other| {
                other.id != id
                    && other.start < clip.start
                    && other.end() > clip.start
                    && other.end() <= clip.end()
            })
            .max_by_key(|other| other.start);
        let Some(other) = other else {
            self.set_status("Crossfade needs an earlier overlapping clip on this track.");
            return;
        };
        let frames = other.end() - clip.start;
        let other_id = other.id;
        self.store_undo();
        if let Some(other) = self.session.clip_mut(other_id) {
            other.fade_out = frames;
        }
        if let Some(clip) = self.session.clip_mut(id) {
            clip.fade_in = frames;
        }
        self.refresh_playing_mix();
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
