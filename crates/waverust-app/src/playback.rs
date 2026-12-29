use crate::{
    events::AppEvent,
    jobs::{ImportTarget, Job},
    state::Studio,
};
use std::sync::mpsc;
use waverust_audio::{AudioEngine, Mix};
use waverust_core::{Clip, Frame, MAX_FRAMES, display_name};

impl Studio {
    pub fn update_mix(&mut self) {
        if self.playing {
            self.start();
        }
    }

    pub fn refresh_playing_mix(&mut self) {
        self.stop_sample_preview();
        if self.playing
            && let Some(output) = self.output.as_deref()
        {
            output.replace_mix(
                Mix::new_with_crossfade(
                    &self.session,
                    &self.audio,
                    self.preferences.auto_crossfade,
                )
                .with_metronome(
                    self.session.bpm,
                    self.session.anchor,
                    self.preferences
                        .metronome
                        .then_some(self.preferences.metronome_db),
                ),
            );
        }
    }

    pub fn take_playback_peaks(&self) -> Frame {
        if self.playing {
            self.output
                .as_deref()
                .map_or([0.0; 2], AudioEngine::take_playback_peaks)
        } else {
            [0.0; 2]
        }
    }

    pub fn set_master_db(&mut self, db: f32) {
        self.dirty |= self.preferences.master_db != db;
        self.preferences.master_db = db;
        if let Some(output) = self.output.as_deref_mut() {
            output.set_master_db(db);
        }
    }

    pub fn set_tempo(&mut self, guess: Option<waverust_dsp::Tempo>) {
        if let Some(guess) = guess {
            self.session.bpm = guess.bpm;
            self.session.anchor = guess.first_beat;
            self.set_status(format!("Estimated tempo {:.2} BPM", guess.bpm));
        } else {
            self.set_status(
                "Tempo unclear. Editing is ready. Set BPM manually to align the beat grid.",
            );
        }
    }

    pub fn poll(&mut self) {
        if let Some(error) = self.output.as_deref_mut().and_then(AudioEngine::take_error) {
            self.playing = false;
            self.events.push(AppEvent::AudioError(error.clone()));
            self.set_status(error);
        }
        if self.playing {
            let end = self.sample_preview_end.unwrap_or_else(|| {
                if self.preferences.loop_playback {
                    self.session
                        .loop_range
                        .map_or(self.session.end(), |[_, to]| to.max(self.session.end()))
                } else {
                    self.session.end()
                }
            });
            if let Some(position) = self.output.as_deref().and_then(AudioEngine::position) {
                let frame = self.playback_start.saturating_add(position);
                self.cursor = if self.sample_preview_end.is_none()
                    && self.preferences.loop_playback
                    && end > 0
                {
                    let [from, to] = self
                        .session
                        .loop_range
                        .filter(|[a, b]| a < b && *b <= end)
                        .unwrap_or([0, end]);
                    from + frame.saturating_sub(from) % (to - from)
                } else {
                    frame.min(end)
                };
            } else {
                self.playing = false;
                self.sample_preview_end = None;
                self.cursor = end;
                if let Some(output) = self.output.as_deref_mut() {
                    output.stop();
                }
            }
        }
        let Some(rx) = &self.pending else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Background task ended unexpectedly".into())
            }
        };
        self.pending = None;
        if self
            .job_progress
            .take()
            .is_some_and(|progress| progress.check().is_err())
        {
            self.set_status("Operation cancelled");
            return;
        }
        match result {
            Err(error) => self.set_status(error.to_string()),
            Ok(Job::Imported(files, errors, guess, target, mut media)) => {
                let mut errors = errors;
                let mut frame = match target {
                    ImportTarget::NewTracks { frame } | ImportTarget::Track { frame, .. } => frame,
                };
                let mut imported = 0usize;
                let mut estimate = guess;
                for (path, file) in files {
                    let length = file.len();
                    if frame + length > MAX_FRAMES {
                        errors.push(format!(
                            "{}: Clip would exceed the {}-minute timeline",
                            display_name(&path),
                            waverust_core::model::MAX_MINUTES
                        ));
                        continue;
                    }
                    if imported == 0 {
                        if let Some(directory) = media.take() {
                            let _ = directory.keep();
                        }
                        self.store_undo();
                        self.set_status("Audio imported");
                    }
                    imported += 1;
                    let row = match target {
                        ImportTarget::NewTracks { .. } => self.session.tracks.len(),
                        ImportTarget::Track { row, .. } => row,
                    };
                    self.audio.insert(path.clone(), file);
                    self.insert_clip_at_row(Clip::new(path, 0, 0, length), row, frame);
                    if let Some(mut found) = estimate.take() {
                        found.first_beat += frame;
                        self.set_tempo(Some(found));
                    }
                    if matches!(target, ImportTarget::Track { .. }) {
                        frame += length;
                    }
                }
                if imported > 0 {
                    self.events.push(AppEvent::AudioImported(imported));
                    self.update_mix();
                }
                if !errors.is_empty() {
                    self.set_status(errors.join(" · "));
                }
            }
            Ok(Job::SampleLoaded(path, audio)) => self.complete_sample_load(path, audio),
            Ok(Job::Opened(path, mut session, audio, changed, master)) => {
                if path.is_none() {
                    self.preserve_recovery();
                }
                self.reset();
                session.ensure_ids();
                self.track = session.tracks.first().map(|t| t.id);
                self.audio = audio;
                self.session = session;
                if let Some(db) = master {
                    self.set_master_db(db);
                }
                self.path.clone_from(&path);
                self.dirty = changed;
                if let Some(path) = path {
                    self.events.push(AppEvent::ProjectOpened(path));
                    self.set_status(if changed {
                        "Project opened with replacement audio"
                    } else {
                        "Project opened"
                    });
                } else {
                    self.set_status("Recovered project. Use Save to choose a project file.");
                }
            }
            Ok(Job::Detected(guess)) => {
                if guess.is_some() {
                    self.store_undo();
                }
                self.set_tempo(guess);
            }
            Ok(Job::SampleIndex(files)) => {
                self.sample_index = files;
            }
            Ok(Job::PaintSample(path, audio)) => {
                self.audio.insert(path.clone(), audio);
                self.paint_sample = Some(path);
            }
            Ok(Job::VstLoaded { track, effect }) => {
                if self
                    .session
                    .track(track)
                    .is_some_and(|track| track.plugins.len() < 8)
                {
                    self.store_undo();
                    if let Some(track) =
                        self.session.tracks.iter_mut().find(|item| item.id == track)
                    {
                        track.plugins.push(effect);
                    }
                    self.refresh_playing_mix();
                }
            }
            Ok(Job::Transients {
                original,
                positions,
            }) => {
                if self.clip(original.id) == Some(&original) {
                    self.store_undo();
                    let count = positions.len();
                    if let Some(clip) = self.session.clip_mut(original.id) {
                        clip.transients = positions;
                    }
                    self.set_status(format!("{count} transient markers"));
                }
            }
            Ok(Job::KickLoaded {
                original,
                path,
                audio,
                mute_source,
            }) => {
                if self.clip(original.id) == Some(&original) {
                    self.store_undo();
                    self.audio.insert(path.clone(), audio.clone());
                    if mute_source && let Some(source) = self.session.clip_mut(original.id) {
                        source.effects.silent = true;
                    }
                    let track = self.session.add_track("Kick replacement".into());
                    if let Some(row) = self.session.track_index(track) {
                        self.session.tracks[row].one_shots = true;
                        for &at in &original.transients {
                            let start = original.start + at;
                            let length = audio.len().min(waverust_core::MAX_FRAMES - start);
                            if length > 0 {
                                self.session
                                    .insert_clip(track, Clip::new(path.clone(), start, 0, length));
                            }
                        }
                    }
                    self.refresh_playing_mix();
                }
            }
            Ok(Job::MaintenanceOpened) => self.set_status(self.preferences.language.text(
                "Setup opened. Close WaveRust before applying an update.",
                "Setup geöffnet. WaveRust vor dem Update schließen.",
            )),
            Ok(Job::MaintenanceDone) => self.set_status(self.preferences.language.text(
                "Optional runtime installed",
                "Optionale Laufzeit installiert",
            )),
            Ok(Job::UpdateChecked(release)) => {
                let current = waverust_storage::updates::version(env!("CARGO_PKG_VERSION"));
                let newer = waverust_storage::updates::version(&release.tag_name) > current;
                self.set_status(if newer {
                    format!(
                        "{} {}",
                        self.preferences
                            .language
                            .text("Update available:", "Update verfügbar:"),
                        release.tag_name
                    )
                } else {
                    self.preferences
                        .language
                        .text("WaveRust is up to date", "WaveRust ist aktuell")
                        .into()
                });
            }
            Ok(Job::Autosaved) => {}
            Ok(Job::Spectrogram(data)) => {
                self.spectrogram = Some(std::sync::Arc::new(data));
                self.set_status("Source spectrogram ready");
            }
            Ok(Job::PortableSaved(path)) => {
                self.set_status(format!("Saved portable copy {}", display_name(&path)))
            }
            Ok(Job::ClipsMerged {
                track,
                clips,
                source,
                audio,
            }) => {
                self.complete_merge(track, clips, source, audio);
            }
            Ok(Job::StemsSeparated {
                original,
                directory,
                stems,
            }) => {
                self.complete_stem_separation(original, directory, stems);
            }
            Ok(Job::ClipStretched {
                original,
                parameters,
                source,
                audio,
            }) => {
                if self.clip(original.id) != Some(&original) {
                    self.set_status("Clip changed during rendering");
                    return;
                }
                let path = match source.persist() {
                    Ok(path) => path,
                    Err(error) => {
                        self.set_status(format!("Could not store audio: {error}"));
                        return;
                    }
                };
                let length = audio.len();
                self.store_undo();
                self.audio.insert(path.clone(), audio);
                let mut clip = original.clone();
                clip.path = path;
                clip.offset = 0;
                clip.length = length;
                clip.stretch = Some(parameters);
                clip.transients.clear();
                clip.range_fades = original
                    .range_fades
                    .iter()
                    .filter_map(|fade| fade.rescaled(original.offset, original.length, length))
                    .collect();
                clip.fade_in =
                    (original.fade_in as u64 * length as u64 / original.length as u64) as usize;
                clip.fade_out =
                    (original.fade_out as u64 * length as u64 / original.length as u64) as usize;
                if let Some(target) = self.session.clip_mut(original.id) {
                    *target = clip;
                }
                self.range = None;
                self.refresh_playing_mix();
                self.set_status("Stretch and pitch ready");
            }
            Ok(Job::ClipRendered {
                original,
                path,
                wav,
                audio,
            }) => {
                if self.clip(original.id) != Some(&original) || self.audio.contains_key(&path) {
                    self.set_status("Clip or destination changed during rendering");
                    return;
                }
                if let Err(error) = wav.persist_new(&path) {
                    self.set_status(format!("Could not save rendered clip: {error}"));
                    return;
                }
                let length = audio.len();
                self.store_undo();
                self.audio.insert(path.clone(), audio);
                let mut clip = original.clone();
                clip.path = path;
                clip.offset = 0;
                clip.length = length;
                clip.stretch = None;
                clip.transients.clear();
                clip.range_fades = original
                    .range_fades
                    .iter()
                    .filter_map(|fade| fade.rescaled(original.offset, original.length, length))
                    .collect();
                clip.fade_in =
                    (original.fade_in as u64 * length as u64 / original.length as u64) as usize;
                clip.fade_out =
                    (original.fade_out as u64 * length as u64 / original.length as u64) as usize;
                if let Some(target) = self.session.clip_mut(original.id) {
                    *target = clip;
                }
                self.range = None;
                self.update_mix();
                self.set_status("Rendered clip ready");
            }
            Ok(Job::ExportReady(export)) => {
                let clips = export.peak() > 1.0;
                self.export_warning = Some(export);
                if clips {
                    self.set_status("Export is waiting for clipping confirmation");
                } else {
                    self.finish_export(true);
                }
            }
        }
    }

    pub fn output(&mut self) -> Option<&mut (dyn AudioEngine + 'static)> {
        if self.output.is_none() {
            match (self.audio_opener)() {
                Ok(output) => self.output = Some(output),
                Err(error) => {
                    let msg = format!("Audio output unavailable: {error}");
                    self.events.push(AppEvent::AudioError(msg.clone()));
                    self.set_status(msg);
                    return None;
                }
            }
        }
        self.output.as_deref_mut()
    }

    pub fn start(&mut self) {
        self.sample_preview_end = None;
        let end = if self.preferences.loop_playback {
            self.session
                .loop_range
                .map_or(self.session.end(), |[_, to]| to.max(self.session.end()))
        } else {
            self.session.end()
        };
        if end == 0 {
            self.pause();
            return;
        }
        if self.cursor >= end {
            self.cursor = 0;
        }
        let start = self.cursor;
        let mix =
            Mix::new_with_crossfade(&self.session, &self.audio, self.preferences.auto_crossfade);
        self.play_mix(mix, start, self.preferences.loop_playback);
    }

    pub(crate) fn play_mix(&mut self, mix: Mix, start: usize, looped: bool) {
        let start = if looped && self.sample_preview_end.is_none() {
            self.session
                .loop_range
                .filter(|[from, to]| from < to && *to <= waverust_core::MAX_FRAMES)
                .map_or(start, |[from, to]| {
                    if start < from || start >= to {
                        from
                    } else {
                        start
                    }
                })
        } else {
            start
        };
        let mix = mix.with_metronome(
            self.session.bpm,
            self.session.anchor,
            self.preferences
                .metronome
                .then_some(self.preferences.metronome_db),
        );
        let device = self.preferences.output_device.clone();
        let buffer = self.preferences.audio_buffer_frames;
        let master_db = self.preferences.master_db;
        if let Some(output) = self.output() {
            output.configure(device.as_deref(), buffer);
            output.set_master_db(master_db);
            output.play(mix, start, looped);
            if let Some(error) = output.take_error() {
                self.playing = false;
                self.events.push(AppEvent::AudioError(error.clone()));
                self.set_status(error);
                return;
            }
            self.playback_start = start;
            self.playing = true;
        }
    }

    pub fn pause(&mut self) {
        self.sample_preview_end = None;
        self.playing = false;
        if let Some(output) = &mut self.output {
            output.stop();
        }
    }

    pub fn seek(&mut self, frame: usize) {
        self.cursor = frame;
        self.update_mix();
    }

    pub fn select_range(&mut self, a: usize, b: usize) {
        self.range = (a != b).then_some((a.min(b), a.max(b)));
        self.seek(a.min(b));
    }
}
