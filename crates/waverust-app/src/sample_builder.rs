use std::{path::PathBuf, sync::Arc};

use waverust_audio::Mix;
use waverust_core::{
    Audio, Lane, MAX_BPM, MAX_FRAMES, MAX_LANES, MIN_BPM, Pattern, SAMPLE_RATE, Track, beat_frames,
};
use waverust_storage::{self as storage, codec::ResamplingQuality};

use crate::{Studio, jobs::Job};

impl Studio {
    pub fn load_builder_sample(&mut self, path: PathBuf) {
        if self.pending.is_some() || self.session.pattern.lanes.len() >= MAX_LANES {
            return;
        }
        if let Some(audio) = self.audio.get(&path).cloned() {
            self.complete_sample_load(path, audio);
            return;
        }
        let remaining = storage::MAX_PROJECT_AUDIO
            .saturating_sub(self.audio.values().map(|file| file.len()).sum());
        self.controlled_job("Reading sample…", move |progress| {
            let (audio, _) = storage::codec::decode_controlled(
                &path,
                remaining,
                ResamplingQuality::High,
                |done, total| {
                    progress.report_fraction(
                        total.map_or(0.0, |total| done as f32 / total.max(1) as f32),
                    )
                },
            )?;
            progress.check()?;
            Ok(Job::SampleLoaded(path, Arc::new(audio)))
        });
    }

    pub(crate) fn complete_sample_load(&mut self, path: PathBuf, audio: Arc<Audio>) {
        if self.session.pattern.lanes.len() >= MAX_LANES {
            return;
        }
        self.store_undo();
        self.audio.insert(path.clone(), audio);
        self.session.pattern.lanes.push(Lane {
            sample: path,
            gain: 1.0,
            mute: false,
            steps: 0,
        });
        self.set_status("Sample added to the builder.");
    }

    pub fn set_sample_pattern(&mut self, pattern: Pattern) {
        if self.pending.is_none() && pattern != self.session.pattern && pattern.valid(&self.audio) {
            self.stop_sample_preview();
            self.store_undo();
            self.session.pattern = pattern;
        }
    }

    /// The nearest sixteenth note to the selection or playhead, with an optional timing offset.
    pub fn sample_pattern_start(
        &self,
        start: usize,
        nudge_ms: i32,
        own_tempo: Option<f64>,
    ) -> usize {
        let step = beat_frames(self.session.bpm) / 4.0;
        let phase = self.session.anchor as f64;
        let nearest = ((start as f64 - phase) / step).round();
        let nudge = f64::from(nudge_ms.clamp(-50, 50)) * f64::from(SAMPLE_RATE) / 1000.0;
        let aligned = if own_tempo.is_some() {
            start as f64
        } else {
            phase + nearest * step
        };
        (aligned + nudge).round().clamp(0.0, MAX_FRAMES as f64) as usize
    }

    fn sample_tracks(
        &self,
        anchor: usize,
        repeats: usize,
        nudge_ms: i32,
        own_tempo: Option<f64>,
    ) -> Option<(Vec<Track>, usize, usize)> {
        let pattern = &self.session.pattern;
        if self.pending.is_some() || !(1..=64).contains(&repeats) || !pattern.valid(&self.audio) {
            return None;
        }
        let bpm = own_tempo.unwrap_or(self.session.bpm);
        if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return None;
        }
        let start = self.sample_pattern_start(anchor, nudge_ms, own_tempo);
        let end = start + (beat_frames(bpm) * (pattern.bars * repeats * 4) as f64).round() as usize;
        if end > MAX_FRAMES {
            return None;
        }
        let mut tracks = pattern.tracks(&self.audio, bpm, start, repeats);
        tracks.retain(|track| !track.mute);
        for track in &mut tracks {
            track.one_shots = true;
        }
        let end = tracks
            .iter()
            .flat_map(|track| &track.clips)
            .map(|clip| clip.end())
            .max()
            .unwrap_or(end)
            .max(end);
        (!tracks.is_empty()).then_some((tracks, start, end))
    }

    pub fn insert_sample_pattern(
        &mut self,
        anchor: usize,
        repeats: usize,
        nudge_ms: i32,
        own_tempo: Option<f64>,
    ) {
        let Some((tracks, _, _)) = self.sample_tracks(anchor, repeats, nudge_ms, own_tempo) else {
            self.set_status(
                "Choose at least one sample step and fit the pattern inside the timeline.",
            );
            return;
        };
        self.stop_sample_preview();
        self.store_undo();
        for mut track in tracks {
            track.id = self.session.allocate_track_id();
            for clip in &mut track.clips {
                clip.id = self.session.allocate_clip_id();
            }
            self.track = Some(track.id);
            self.selected = track.clips.first().map(|clip| clip.id);
            self.session.tracks.push(track);
        }
        self.set_status("Sample pattern inserted as editable clips.");
        self.update_mix();
    }

    pub fn preview_sample_pattern(
        &mut self,
        anchor: usize,
        repeats: usize,
        nudge_ms: i32,
        own_tempo: Option<f64>,
    ) {
        let Some((tracks, start, end)) = self.sample_tracks(anchor, repeats, nudge_ms, own_tempo)
        else {
            self.set_status(
                "Choose at least one sample step and fit the pattern inside the timeline.",
            );
            return;
        };
        let mut preview = self.session.clone();
        let solo = preview.solo_active();
        preview.tracks.extend(tracks.into_iter().map(|mut track| {
            track.solo = solo;
            track
        }));
        let mut mix =
            Mix::new_with_crossfade(&preview, &self.audio, self.preferences.auto_crossfade);
        mix.end = end;
        self.cursor = start;
        self.sample_preview_end = Some(end);
        self.play_mix(mix, start, false);
    }

    pub fn stop_sample_preview(&mut self) {
        if self.sample_preview_end.is_some() {
            self.pause();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use waverust_core::Preferences;

    #[test]
    fn sample_steps_use_beat_phase_or_custom_downbeat_and_undo_together() {
        let mut studio = Studio::with_preferences(Preferences::default());
        let path = PathBuf::from("Kick.wav");
        studio.complete_sample_load(path, Arc::new(Audio::new(vec![[0.1; 2]; 9_000])));
        studio.session.bpm = 120.0;
        studio.session.anchor = 1_000;
        studio.session.pattern.lanes[0].steps = 0b11;

        studio.preview_sample_pattern(2_000, 2, 1, None);
        assert!(studio.playing);
        assert!(studio.session.tracks.is_empty());
        assert_eq!(studio.cursor, 1_048);
        studio.stop_sample_preview();
        assert!(!studio.playing);

        studio.insert_sample_pattern(2_000, 2, 1, None);
        let track = &studio.session.tracks[0];
        let starts: Vec<_> = track.clips.iter().map(|clip| clip.start).collect();
        assert_eq!(starts, [1_048, 7_048, 97_048, 103_048]);
        assert_eq!(track.effective_fades(0, true), (0, 0));
        studio.undo_or_redo(true);
        assert!(studio.session.tracks.is_empty());

        studio.insert_sample_pattern(3_000, 1, 0, Some(150.0));
        let starts: Vec<_> = studio.session.tracks[0]
            .clips
            .iter()
            .map(|clip| clip.start)
            .collect();
        assert_eq!(starts, [3_000, 7_800]);
    }
}
