use crate::{
    events::AppEvent,
    jobs::{ImportTarget, Job},
    ports::DialogService,
    state::{MAX_TIMELINE_ZOOM, MIN_TIMELINE_ZOOM, Studio},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use waverust_audio::Mix;
use waverust_core::{
    Action, MAX_FRAMES, MAX_LANES, Pattern, SAMPLE_RATE, ZoomAnchor, built_in, display_name,
};
use waverust_dsp as tempo;
use waverust_storage as storage;

impl Studio {
    pub fn allow_discard(&self, dialogs: &dyn DialogService) -> bool {
        !self.dirty || dialogs.confirm_discard()
    }

    pub fn import(&mut self, paths: Vec<PathBuf>, target: ImportTarget) {
        if paths.is_empty() {
            return;
        }
        let estimate = self.session.end() == 0 && matches!(target, ImportTarget::NewTracks { .. });
        let mut cache = self.audio.clone();
        self.job("Reading audio…", move || {
            let mut imported = Vec::new();
            let mut errors = Vec::new();
            let mut remaining = storage::MAX_PROJECT_AUDIO
                .saturating_sub(cache.values().map(|file| file.frames.len()).sum());
            for path in paths {
                if let Some(file) = cache.get(&path) {
                    imported.push((path, file.clone()));
                    continue;
                }
                match storage::decode(&path, remaining) {
                    Ok(file) => {
                        remaining -= file.frames.len();
                        let file = Arc::new(file);
                        cache.insert(path.clone(), file.clone());
                        imported.push((path, file));
                    }
                    Err(error) => errors.push(format!("{}: {error}", display_name(&path))),
                }
            }
            let guess = if estimate {
                imported
                    .iter()
                    .find(|(_, file)| matches!(target, ImportTarget::NewTracks { frame } if frame + file.frames.len() <= MAX_FRAMES))
                    .and_then(|(_, file)| tempo::detect(&file.frames))
            } else {
                None
            };
            Ok(Job::Imported(imported, errors, guess, target))
        });
    }

    pub fn can_edit(&self, action: Action) -> bool {
        if self.pending.is_some() {
            return false;
        }
        let has_audio = self.range.map_or(
            self.selected.and_then(|id| self.clip(id)).is_some(),
            |(from, to)| {
                self.track
                    .and_then(|id| self.session.track(id))
                    .is_some_and(|track| {
                        track
                            .clips
                            .iter()
                            .any(|clip| clip.start < to && clip.end() > from)
                    })
            },
        );
        match action {
            Action::Cut | Action::Copy => has_audio,
            Action::Paste => !self.clipboard.is_empty(),
            Action::Split => self.clip_to_split().is_some(),
            Action::Crop => self.range.is_some() && has_audio,
            Action::RippleDelete => self.range.is_some(),
            _ => true,
        }
    }

    pub fn zoom_timeline(&mut self, factor: f32, pointer_offset: Option<f32>) {
        let zoom = (self.zoom * factor).clamp(MIN_TIMELINE_ZOOM, MAX_TIMELINE_ZOOM);
        if zoom == self.zoom {
            return;
        }
        let rate = f64::from(SAMPLE_RATE);
        let width = f64::from(self.timeline_width);
        let current_scale = f64::from(self.zoom) / rate;
        let new_scale = f64::from(zoom) / rate;
        let (frame, pixel) = if let Some(pointer) =
            pointer_offset.filter(|_| self.preferences.zoom_anchor == ZoomAnchor::Pointer)
        {
            let pixel = f64::from(pointer).clamp(0.0, width);
            (self.view_start as f64 + pixel / current_scale, pixel)
        } else {
            let frame = self.cursor as f64;
            let pixel = (frame - self.view_start as f64) * current_scale;
            let pixel = if (0.0..=width).contains(&pixel) {
                pixel
            } else {
                width / 2.0
            };
            (frame, pixel)
        };
        let limit = (MAX_FRAMES as f64 - width / new_scale).max(0.0);
        self.view_start = (frame - pixel / new_scale).round().clamp(0.0, limit) as usize;
        self.zoom = zoom;
        self.follow_playhead = false;
    }

    fn is_audio_path(&self, path: &Path) -> bool {
        let canonical = path.canonicalize().ok();
        self.audio.keys().any(|source| {
            source == path
                || canonical
                    .as_ref()
                    .is_some_and(|dest| source.canonicalize().as_ref().is_ok_and(|src| src == dest))
        })
    }

    fn save(&mut self, save_as: bool, dialogs: &dyn DialogService) {
        let path = if save_as || self.path.is_none() {
            dialogs.pick_project_save()
        } else {
            self.path.clone()
        };
        if let Some(path) = path {
            if self.is_audio_path(&path) {
                self.set_status("Choose a destination outside the project source files");
                return;
            }
            match storage::save(&path, &self.session) {
                Ok(()) => {
                    self.set_status(format!("Saved {}", display_name(&path)));
                    self.path = Some(path.clone());
                    self.dirty = false;
                    self.events.push(AppEvent::ProjectSaved(path));
                }
                Err(error) => self.set_status(format!("Could not save project: {error}")),
            }
        }
    }

    pub fn run(&mut self, action: Action, dialogs: &dyn DialogService) {
        if self.pending.is_some()
            && !matches!(
                action,
                Action::Play
                    | Action::Stop
                    | Action::Settings
                    | Action::ZoomIn
                    | Action::ZoomOut
                    | Action::ZoomFit
            )
        {
            return;
        }
        match action {
            Action::Import => {
                if let Some(paths) = dialogs.pick_audio_files() {
                    self.import(paths, ImportTarget::NewTracks { frame: 0 });
                }
            }
            Action::Open => {
                if self.allow_discard(dialogs)
                    && let Some(path) = dialogs.pick_project_open()
                {
                    self.job("Opening project…", move || {
                        let (session, audio) = storage::open(&path)?;
                        Ok(Job::Opened(path, session, audio))
                    });
                }
            }
            Action::New => {
                if self.allow_discard(dialogs) {
                    self.reset();
                    self.set_status("New project");
                }
            }
            Action::Save => self.save(false, dialogs),
            Action::SaveAs => self.save(true, dialogs),
            Action::Export => {
                if self.session.end() > 0
                    && let Some(path) = dialogs.pick_wav_export()
                {
                    if self.is_audio_path(&path) || self.path.as_ref() == Some(&path) {
                        self.set_status("Choose a destination outside the project source files");
                        return;
                    }
                    let mix = Mix::new(&self.session, &self.audio);
                    self.job("Rendering WAV…", move || {
                        storage::export(&path, &mix)?;
                        Ok(Job::Exported(path))
                    });
                }
            }
            Action::Play => {
                if self.playing || self.beat_playing {
                    self.pause();
                } else if self.beat_mode {
                    self.start_beat();
                } else {
                    self.follow_playhead = true;
                    self.start();
                }
            }
            Action::Stop => {
                self.pause();
                self.cursor = 0;
                self.view_start = 0;
            }
            Action::AddTrack => {
                self.store_undo();
                let next_num = self.session.tracks.len() + 1;
                let id = self.session.add_track(format!("Audio {next_num}"));
                self.track = Some(id);
                self.selected = None;
            }
            Action::RemoveTrack => {
                if let Some(track_id) = self.track
                    && let Some(row) = self.session.track_index(track_id)
                {
                    self.remove_track_at(row);
                }
            }
            Action::Split | Action::TrimStart | Action::TrimEnd => {
                let target = if action == Action::Split {
                    self.clip_to_split()
                } else {
                    self.selected
                };
                if let Some(clip_id) = target
                    && let Some((row, index)) = self.clip_location(clip_id)
                {
                    let mut clip = self.session.tracks[row].clips[index].clone();
                    if let Some(mut right) = clip.split(self.cursor) {
                        self.store_undo();
                        let track_id = self.session.tracks[row].id;
                        if action == Action::TrimStart {
                            right.id = clip.id;
                            self.session.tracks[row].clips[index] = right;
                        } else if action == Action::TrimEnd {
                            self.session.tracks[row].clips[index] = clip;
                        } else {
                            self.session.tracks[row].clips[index] = clip;
                            right.id = self.session.allocate_clip_id();
                            let right_id = right.id;
                            self.session.tracks[row].clips.insert(index + 1, right);
                            self.selected = Some(right_id);
                            self.track = Some(track_id);
                            self.range = None;
                            self.set_status("Clip split");
                        }
                        self.update_mix();
                    }
                }
            }
            Action::Delete | Action::Cut | Action::Crop | Action::RippleDelete => {
                if action == Action::Cut {
                    let clips = self.selected_clips();
                    if clips.is_empty() {
                        return;
                    }
                    self.clipboard = clips;
                    self.set_status("Audio cut");
                }
                self.remove_selection(action);
            }
            Action::Copy => {
                let clips = self.selected_clips();
                if !clips.is_empty() {
                    self.clipboard = clips;
                    self.set_status("Audio copied");
                }
            }
            Action::Paste => self.paste_clips(self.clipboard.clone(), self.snap(self.cursor)),
            Action::Duplicate => {
                if let Some(end) = self
                    .range
                    .map(|(_, end)| end)
                    .or_else(|| self.selected.and_then(|id| self.clip(id)).map(|c| c.end()))
                {
                    self.paste_clips(self.selected_clips(), end);
                }
            }
            Action::RangeTool => self.range_tool = !self.range_tool,
            Action::ClearRange => {
                self.range = None;
                self.group.clear();
                self.drag = None;
            }
            Action::Undo => self.undo_or_redo(true),
            Action::Redo => self.undo_or_redo(false),
            Action::Analyze => {
                let clip = self
                    .selected
                    .and_then(|id| self.clip(id))
                    .or_else(|| self.session.tracks.iter().flat_map(|t| &t.clips).next());
                if let Some(clip) = clip
                    && let Some(audio) = self.audio.get(&clip.path)
                {
                    let audio = audio.clone();
                    let (offset, end, start) = (clip.offset, clip.offset + clip.length, clip.start);
                    self.job("Detecting beat…", move || {
                        Ok(Job::Detected(
                            tempo::detect(&audio.frames[offset..end]).map(|mut guess| {
                                guess.first_beat += start;
                                guess
                            }),
                        ))
                    });
                }
            }
            Action::SetBeat => {
                self.store_undo();
                self.session.anchor = self.cursor;
            }
            Action::Snap => {
                self.preferences.snap = !self.preferences.snap;
                self.persist_preferences();
            }
            Action::Settings => {
                self.settings = !self.settings;
                self.binding = None;
            }
            Action::Library => {
                if let Some(folder) = dialogs.pick_folder() {
                    self.scan(folder);
                }
            }
            Action::Insert if self.beat_mode => {
                if self.sample.is_some() {
                    self.run(Action::BeatSample, dialogs);
                }
            }
            Action::Insert => {
                if let Some(path) = self.sample.clone() {
                    self.import(
                        vec![path],
                        ImportTarget::Track {
                            row: self.active_track_index(),
                            frame: self.snap(self.cursor),
                        },
                    );
                }
            }
            Action::Preview => {
                if let Some(path) = self.sample.clone() {
                    let existing = self.audio.get(&path).cloned();
                    self.job("Loading preview…", move || {
                        let file = match existing {
                            Some(file) => file,
                            None => Arc::new(storage::decode(&path, MAX_FRAMES)?),
                        };
                        Ok(Job::Preview(path, file))
                    });
                }
            }
            Action::Mode => {
                self.pause();
                self.beat_mode = !self.beat_mode;
            }
            Action::LoadKit => {
                if !self.session.pattern.lanes.is_empty() {
                    self.set_status("Remove the current pattern lanes before loading the kit");
                    return;
                }
                let lanes = Pattern::kit();
                self.store_undo();
                for lane in &lanes {
                    if let Some(sound) = built_in(&lane.sample) {
                        self.audio.insert(lane.sample.clone(), Arc::new(sound));
                    }
                }
                self.session.pattern = Pattern { bars: 1, lanes };
            }
            Action::BeatSample => {
                if self.session.pattern.lanes.len() == MAX_LANES {
                    return;
                }
                let chosen = self.sample.clone().or_else(|| dialogs.pick_audio_file());
                if let Some(path) = chosen {
                    let cached = self.audio.get(&path).cloned();
                    let remaining = storage::MAX_PROJECT_AUDIO
                        .saturating_sub(self.audio.values().map(|a| a.frames.len()).sum());
                    self.job("Reading drum sample…", move || {
                        let file = match cached {
                            Some(file) => file,
                            None => Arc::new(storage::decode(&path, remaining)?),
                        };
                        Ok(Job::BeatSample(path, file))
                    });
                }
            }
            Action::PlaceBeat => {
                let start = self.snap(self.cursor);
                let tracks = self.session.pattern.tracks(
                    &self.audio,
                    self.session.bpm,
                    start,
                    self.beat_repeats,
                );
                if tracks.is_empty() {
                    self.set_status("Enable steps before placing the pattern");
                    return;
                }
                self.pause();
                self.store_undo();
                let first_new_row = self.session.tracks.len();
                self.session.tracks.extend(tracks);
                self.session.ensure_ids();
                self.track = self.session.tracks.get(first_new_row).map(|t| t.id);
                self.selected = self
                    .session
                    .tracks
                    .get(first_new_row)
                    .and_then(|t| t.clips.first())
                    .map(|c| c.id);
                self.range = None;
                self.view_start =
                    start.saturating_sub(tempo::beat_frames(self.session.bpm) as usize);
                self.beat_mode = false;
                self.set_status("Pattern placed on new audio tracks");
            }
            Action::NudgeLeft | Action::NudgeRight | Action::NudgeBack | Action::NudgeForward => {
                if !self.beat_mode
                    && self.range.is_none()
                    && self.drag.is_none()
                    && let Some(anchor) = self.selected
                {
                    let unit = SAMPLE_RATE as isize / 1000;
                    let delta = match action {
                        Action::NudgeLeft => -unit,
                        Action::NudgeRight => unit,
                        Action::NudgeBack => -10 * unit,
                        _ => 10 * unit,
                    };
                    let movement = self.plan_clip_move(anchor, 0, delta, None);
                    self.apply_clip_move(anchor, movement);
                }
            }
            Action::ZoomIn if !self.beat_mode => self.zoom_timeline(1.4, None),
            Action::ZoomOut if !self.beat_mode => self.zoom_timeline(1.0 / 1.4, None),
            Action::ZoomFit if !self.beat_mode => {
                let (from, to) = self.range.unwrap_or((0, self.session.end()));
                if to > from {
                    let rate = SAMPLE_RATE as f32;
                    let width = self.timeline_width;
                    self.zoom = (width * rate / (to - from) as f32)
                        .clamp(MIN_TIMELINE_ZOOM, MAX_TIMELINE_ZOOM);
                    let visible =
                        (width as f64 * f64::from(rate) / f64::from(self.zoom)).ceil() as usize;
                    self.view_start = from.min(MAX_FRAMES.saturating_sub(visible));
                    self.follow_playhead = false;
                }
            }
            Action::ZoomIn | Action::ZoomOut | Action::ZoomFit => {}
        }
    }
}
