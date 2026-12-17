use crate::{Studio, jobs::Job};
use waverust_core::{display_name, model::SPECTRAL_WINDOW};

pub struct Spectrogram {
    pub name: String,
    pub timeline_start: usize,
    pub frames: usize,
    pub columns: Vec<[f32; SPECTRAL_WINDOW / 2 + 1]>,
}

impl Studio {
    pub fn analyze_spectrogram(&mut self) {
        let clip = self.selected.and_then(|id| self.clip(id)).or_else(|| {
            let track = self.track.and_then(|id| self.session.track(id))?;
            track
                .clips
                .iter()
                .find(|clip| {
                    self.range
                        .is_some_and(|(from, to)| clip.start < to && clip.end() > from)
                })
                .or_else(|| {
                    self.clip_at(self.session.track_index(track.id)?, self.cursor)
                        .and_then(|id| self.clip(id))
                })
        });
        let Some(clip) = clip else {
            self.set_status("Select a clip or time range to analyze");
            return;
        };
        let clip = self
            .range
            .map_or_else(|| Some(clip.clone()), |(from, to)| clip.slice(from, to));
        let Some(clip) = clip else {
            self.set_status("Selected range does not overlap this clip");
            return;
        };
        let Some(audio) = self.audio.get(&clip.path).cloned() else {
            self.set_status("This clip has no source audio to analyze");
            return;
        };
        self.controlled_job("Analyzing spectrogram…", move |progress| {
            let fft = waverust_dsp::spectral::Spectral::default();
            let count = clip.length.div_ceil(SPECTRAL_WINDOW / 2).clamp(1, 600);
            let mut columns = Vec::with_capacity(count);
            let mut window = [[0.0; 2]; SPECTRAL_WINDOW];
            for index in 0..count {
                progress.report(index, count)?;
                let position = (2 * index + 1) as u64 * clip.length as u64 / (2 * count) as u64;
                let center = if clip.effects.reversed {
                    clip.length - 1 - position as usize
                } else {
                    position as usize
                };
                let start = (center as isize - (SPECTRAL_WINDOW / 2) as isize).max(0) as usize;
                let padding = (SPECTRAL_WINDOW / 2).saturating_sub(center);
                let length = (clip.length - start).min(SPECTRAL_WINDOW - padding);
                window.fill([0.0; 2]);
                audio.read_into(clip.offset + start, &mut window[padding..padding + length])?;
                columns.push(fft.magnitude_db(&window));
            }
            progress.report(count, count)?;
            Ok(Job::Spectrogram(Spectrogram {
                name: display_name(&clip.path),
                timeline_start: clip.start,
                frames: clip.length,
                columns,
            }))
        });
    }
}
