use crate::{
    events::AppEvent,
    jobs::{ImportTarget, Job},
    state::Studio,
};
use std::sync::mpsc;
use waverust_audio::{AudioEngine, Mix};
use waverust_core::{Clip, Lane, Library, MAX_FRAMES, STEPS_PER_BAR, Session, Track, display_name};

impl Studio {
    pub fn update_mix(&mut self) {
        if self.playing {
            self.start();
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
        if self.beat_playing {
            self.beat_position = self
                .output
                .as_deref()
                .and_then(AudioEngine::position)
                .unwrap_or(0);
        }
        if self.playing {
            if let Some(position) = self.output.as_deref().and_then(AudioEngine::position) {
                self.cursor = (self.playback_start + position).min(self.session.end());
            } else {
                self.playing = false;
                self.cursor = self.session.end();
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
        match result {
            Err(error) => self.set_status(error.to_string()),
            Ok(Job::Imported(files, errors, guess, target)) => {
                let mut errors = errors;
                let mut frame = match target {
                    ImportTarget::NewTracks { frame } | ImportTarget::Track { frame, .. } => frame,
                };
                let mut imported = 0usize;
                let mut estimate = guess;
                for (path, file) in files {
                    let length = file.frames.len();
                    if frame + length > MAX_FRAMES {
                        errors.push(format!(
                            "{}: Clip would exceed the 30-minute timeline",
                            display_name(&path)
                        ));
                        continue;
                    }
                    if imported == 0 {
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
            Ok(Job::Preview(path, file)) => {
                self.set_status(format!("Previewing {}", display_name(&path)));
                let mut track = Track::new(display_name(&path), 0);
                track
                    .clips
                    .push(Clip::new(path.clone(), 0, 0, file.frames.len()));
                let audio = Library::from([(path, file)]);
                let session = Session::with_tracks(vec![track]);
                let mix = Mix::new(&session, &audio);
                self.pause();
                if let Some(output) = self.output() {
                    output.preview(mix);
                }
            }
            Ok(Job::Opened(path, mut session, audio)) => {
                self.reset();
                session.ensure_ids();
                self.track = session.tracks.first().map(|t| t.id);
                self.audio = audio;
                self.session = session;
                self.path = Some(path.clone());
                self.events.push(AppEvent::ProjectOpened(path));
                self.set_status("Project opened");
            }
            Ok(Job::Scanned(folder, files)) => {
                let count = files.len();
                self.set_status(format!("{count} samples"));
                self.samples = files;
                self.sample = None;
                self.preferences.folder = Some(folder.clone());
                self.persist_preferences();
                self.events.push(AppEvent::LibraryScanned(folder, count));
            }
            Ok(Job::Detected(guess)) => {
                if guess.is_some() {
                    self.store_undo();
                }
                self.set_tempo(guess);
            }
            Ok(Job::BeatSample(path, file)) => {
                self.store_undo();
                self.audio.insert(path.clone(), file);
                self.session.pattern.lanes.push(Lane {
                    sample: path,
                    gain: 0.8,
                    mute: false,
                    steps: 0,
                });
                self.set_status("Sample added to pattern");
            }
            Ok(Job::Exported(path)) => {
                self.set_status(format!("Exported {}", display_name(&path)));
                self.events.push(AppEvent::Exported(path));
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
        let end = self.session.end();
        if end == 0 {
            self.pause();
            return;
        }
        if self.cursor >= end {
            self.cursor = 0;
        }
        let start = self.cursor;
        let mix = Mix::new(&self.session, &self.audio);
        if let Some(output) = self.output() {
            output.play(mix, start, false);
            self.playback_start = start;
            self.playing = true;
        }
    }

    pub fn pause(&mut self) {
        self.playing = false;
        self.beat_playing = false;
        self.beat_position = 0;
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

    pub fn refresh_beat(&mut self) {
        if self.beat_playing
            && let Some(output) = &self.output
        {
            output.update_loop(Mix::audition(
                &self.session.pattern,
                &self.audio,
                self.session.bpm,
            ));
        }
    }

    pub fn restart_beat(&mut self) {
        if self.beat_playing {
            self.start_beat();
        }
    }

    pub fn start_beat(&mut self) {
        let mask = u64::MAX >> (64 - self.session.pattern.bars * STEPS_PER_BAR);
        if self
            .session
            .pattern
            .lanes
            .iter()
            .all(|lane| lane.steps & mask == 0 || lane.mute)
        {
            self.pause();
            self.set_status("Enable a step to play the pattern");
            return;
        }
        let mix = Mix::audition(&self.session.pattern, &self.audio, self.session.bpm);
        if let Some(output) = self.output() {
            output.play(mix, 0, true);
            self.beat_playing = true;
        }
    }
}
