use crate::{Studio, jobs::Job};
use std::{path::PathBuf, sync::Arc};
use waverust_core::{Clip, MAX_FRAMES};

impl Studio {
    pub fn scan_samples(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.sample_index.clear();
        let roots = self.preferences.sample_folders.clone();
        self.controlled_job("Scanning sample folders…", move |progress| {
            let mut queue: Vec<_> = roots.into_iter().map(|path| (path, 0)).collect();
            let mut files = Vec::new();
            let mut seen = std::collections::BTreeSet::new();
            while let Some((directory, depth)) = queue.pop() {
                if seen.len() >= 10000 {
                    break;
                }
                progress.check()?;
                let Ok(directory) = directory.canonicalize() else {
                    continue;
                };
                if depth > 16 || !seen.insert(directory.clone()) {
                    continue;
                }
                let Ok(entries) = directory.read_dir() else {
                    continue;
                };
                for entry in entries.flatten() {
                    progress.check()?;
                    let kind = entry.file_type()?;
                    let path = entry.path();
                    if kind.is_symlink() {
                        continue;
                    }
                    if kind.is_dir() {
                        if queue.len() < 10000 {
                            queue.push((path, depth + 1));
                        }
                    } else if kind.is_file()
                        && path
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| {
                                waverust_storage::EXTENSIONS
                                    .iter()
                                    .any(|known| ext.eq_ignore_ascii_case(known))
                            })
                    {
                        files.push(path);
                        if files.len() >= 10000 {
                            break;
                        }
                    }
                }
                if files.len() >= 10000 {
                    break;
                }
            }
            files.sort();
            files.dedup();
            Ok(Job::SampleIndex(files))
        });
    }
    pub fn select_paint_sample(&mut self, path: PathBuf) {
        if self.pending.is_some() {
            return;
        }
        if self.audio.contains_key(&path) {
            self.paint_sample = Some(path);
            return;
        }
        let remaining = waverust_storage::MAX_PROJECT_AUDIO
            .saturating_sub(self.audio.values().map(|audio| audio.len()).sum());
        self.controlled_job("Loading paint sample…", move |progress| {
            let (audio, _) = waverust_storage::codec::decode_controlled(
                &path,
                remaining.min(MAX_FRAMES),
                waverust_storage::codec::ResamplingQuality::High,
                |_, _| progress.check(),
            )?;
            Ok(Job::PaintSample(path, Arc::new(audio)))
        });
    }
    pub fn paint_position(&self, frame: usize) -> usize {
        let step = waverust_core::beat_frames(self.session.bpm) / 4.0;
        let raw_frame = frame;
        let mut frame = if self.preferences.snap {
            (self.session.anchor as f64
                + ((frame as f64 - self.session.anchor as f64) / step).floor() * step)
                .max(0.0) as usize
        } else {
            frame
        };
        if self.preferences.snap && self.preferences.snap_to_transients {
            let tolerance =
                (8.0 / self.zoom.max(0.05) * waverust_core::SAMPLE_RATE as f32) as usize;
            if let Some(target) = self
                .session
                .tracks
                .iter()
                .flat_map(|track| &track.clips)
                .flat_map(|clip| {
                    clip.transients
                        .iter()
                        .map(move |position| clip.start + position)
                })
                .min_by_key(|target| target.abs_diff(raw_frame))
                && target.abs_diff(raw_frame) <= tolerance
                && target.abs_diff(raw_frame) < frame.abs_diff(raw_frame)
            {
                frame = target;
            }
        }
        frame
    }
    pub fn paint_clip(&mut self, row: usize, frame: usize) {
        if self.pending.is_some() {
            return;
        }
        let Some(path) = self.paint_sample.clone() else {
            return;
        };
        let Some(audio) = self.audio.get(&path) else {
            return;
        };
        let frame = self.paint_position(frame);
        if frame >= MAX_FRAMES || audio.is_empty() {
            return;
        }
        let length = audio.len().min(MAX_FRAMES - frame);
        if self.session.tracks.get(row).is_some_and(|track| {
            track
                .clips
                .iter()
                .any(|clip| clip.start == frame && clip.path == path)
        }) {
            return;
        }
        self.store_undo();
        self.insert_clip_at_row(Clip::new(path, frame, 0, length), row, frame);
        if let Some(track) = self.session.tracks.get_mut(row)
            && track.clips.len() == 1
        {
            track.one_shots = true;
        }
        self.refresh_playing_mix();
    }
    pub fn erase_clip(&mut self, id: waverust_core::ClipId) {
        if self.pending.is_some() {
            return;
        }
        if let Some((row, index)) = self.clip_location(id) {
            self.store_undo();
            self.session.tracks[row].clips.remove(index);
            self.selected = None;
            self.refresh_playing_mix();
        }
    }
    pub fn add_vst(&mut self, track: waverust_core::TrackId, path: PathBuf) {
        if self.pending.is_some()
            || self
                .session
                .track(track)
                .is_none_or(|track| track.plugins.len() >= 8)
        {
            return;
        }
        self.job("Inspecting VST3 in isolated helper…", move || {
            Ok(Job::VstLoaded {
                track,
                effect: waverust_audio::plugins::inspect(&path)?,
            })
        });
    }
    pub fn edit_vst_chain(
        &mut self,
        track: waverust_core::TrackId,
        effects: Vec<waverust_core::model::VstEffect>,
    ) {
        if self.pending.is_some()
            || effects.len() > 8
            || effects.iter().any(|effect| !effect.valid())
            || self
                .session
                .track(track)
                .is_none_or(|track| track.plugins == effects)
        {
            return;
        }
        self.store_undo();
        if let Some(track) = self.session.tracks.iter_mut().find(|item| item.id == track) {
            track.plugins = effects;
        }
        self.refresh_playing_mix();
    }
}
