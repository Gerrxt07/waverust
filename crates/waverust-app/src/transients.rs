use crate::{Studio, jobs::Job};
use std::{path::PathBuf, sync::Arc};
impl Studio {
    pub fn analyze_transients(
        &mut self,
        id: waverust_core::ClipId,
        kick_only: bool,
        threshold: f32,
        distance_ms: usize,
    ) {
        if self.pending.is_some() {
            return;
        }
        let Some(original) = self.clip(id).cloned() else {
            return;
        };
        let Some(source) = self.audio.get(&original.path).cloned() else {
            return;
        };
        self.controlled_job("Analyzing transients…", move |progress| {
            let mut positions = waverust_dsp::transients::detect_controlled(
                &source,
                original.offset..original.offset + original.length,
                kick_only,
                threshold,
                distance_ms,
                |done, total| {
                    progress
                        .report(done, total)
                        .map_err(|error| std::io::Error::other(error.to_string()))
                },
            )?;
            if original.effects.reversed {
                positions = positions
                    .into_iter()
                    .map(|position| original.length - 1 - position)
                    .rev()
                    .collect();
            }
            progress.check()?;
            Ok(Job::Transients {
                original,
                positions,
            })
        });
    }
    pub fn replace_kicks(&mut self, id: waverust_core::ClipId, path: PathBuf, mute_source: bool) {
        if self.pending.is_some() {
            return;
        }
        let Some(original) = self
            .clip(id)
            .filter(|clip| !clip.transients.is_empty())
            .cloned()
        else {
            return;
        };
        if original.transients.len() > 20000 {
            self.set_status(
                "Too many replacement hits; increase the detection threshold or minimum distance",
            );
            return;
        }
        let remaining = waverust_storage::MAX_PROJECT_AUDIO
            .saturating_sub(self.audio.values().map(|audio| audio.len()).sum());
        self.controlled_job("Loading replacement kick…", move |progress| {
            let (audio, _) = waverust_storage::codec::decode_controlled(
                &path,
                remaining.min(waverust_core::SAMPLE_RATE as usize * 30),
                waverust_storage::codec::ResamplingQuality::High,
                |_, _| progress.check(),
            )?;
            Ok(Job::KickLoaded {
                original,
                path,
                audio: Arc::new(audio),
                mute_source,
            })
        });
    }
}
