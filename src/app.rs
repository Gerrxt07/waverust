use crate::{
    audio::{self, Output, Result},
    beat::{self, Lane, Pattern},
    preferences::{Action, Binding, Preferences, ZoomAnchor},
    session::{Audio, Clip, Library, MAX_FRAMES, Mix, Session, Track},
    storage,
    tempo::{self, Tempo},
};
use eframe::egui;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
};

const MIN_TIMELINE_ZOOM: f32 = 0.25;
const MAX_TIMELINE_ZOOM: f32 = tempo::SAMPLE_RATE as f32 * 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportTarget {
    NewTracks { frame: usize },
    Track { row: usize, frame: usize },
}

pub enum Job {
    Imported(
        Vec<(PathBuf, Arc<Audio>)>,
        Vec<String>,
        Option<Tempo>,
        ImportTarget,
    ),
    Preview(PathBuf, Arc<Audio>),
    Opened(PathBuf, Session, Library),
    Scanned(PathBuf, Vec<PathBuf>),
    Detected(Option<Tempo>),
    Exported(PathBuf),
    BeatSample(PathBuf, Arc<Audio>),
}

pub type ClipId = (usize, usize);

pub struct ClipDrag {
    pub anchor: ClipId,
    pub press_frame: usize,
}

#[derive(Clone, Copy)]
pub struct MoveBy {
    pub frames: isize,
    pub rows: isize,
    pub guide: Option<usize>,
}

pub struct Studio {
    pub session: Session,
    pub audio: Library,
    pub preferences: Preferences,
    pub selected: Option<(usize, usize)>,
    pub track: usize,
    pub cursor: usize,
    pub zoom: f32,
    pub timeline_width: f32,
    pub view_start: usize,
    pub follow_playhead: bool,
    pub drag: Option<ClipDrag>,
    pub group: BTreeSet<ClipId>,
    pub samples: Vec<PathBuf>,
    pub sample: Option<PathBuf>,
    pub search: String,
    pub status: String,
    pub settings: bool,
    pub binding: Option<Action>,
    pub path: Option<PathBuf>,
    pub playing: bool,
    pub dirty: bool,
    pub beat_mode: bool,
    pub beat_playing: bool,
    pub beat_repeats: usize,
    pub beat_position: usize,
    pub range: Option<(usize, usize)>,
    pub range_start: Option<usize>,
    pub range_tool: bool,
    pub logo: Option<egui::TextureHandle>,
    pub pending: Option<mpsc::Receiver<Result<Job>>>,
    output: Option<Output>,
    playback_start: usize,
    undo: Vec<Session>,
    redo: Vec<Session>,
    clipboard: Vec<Clip>,
}

impl Studio {
    pub fn new(ctx: &egui::Context) -> Self {
        let mut preferences: Preferences = storage::preferences_path()
            .and_then(|path| storage::read(&path).ok())
            .unwrap_or_default();
        preferences.migrate();
        let mut studio = Self::with_preferences(preferences);
        if let Ok(icon) =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/waverust.png"))
        {
            studio.logo = Some(ctx.load_texture(
                "WaveRust",
                egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                egui::TextureOptions::LINEAR,
            ));
        }
        if let Some(folder) = studio.preferences.folder.clone() {
            studio.scan(ctx, folder);
        }
        studio
    }

    pub(crate) fn with_preferences(preferences: Preferences) -> Self {
        Self {
            preferences,
            session: Session::default(),
            audio: Library::new(),
            selected: None,
            track: 0,
            cursor: 0,
            zoom: 96.0,
            timeline_width: 0.0,
            view_start: 0,
            follow_playhead: true,
            drag: None,
            group: BTreeSet::new(),
            samples: Vec::new(),
            sample: None,
            search: String::new(),
            status: "Ready".into(),
            settings: false,
            binding: None,
            path: None,
            playing: false,
            dirty: false,
            beat_mode: false,
            beat_playing: false,
            beat_repeats: 1,
            beat_position: 0,
            range: None,
            range_start: None,
            range_tool: false,
            logo: None,
            pending: None,
            output: None,
            playback_start: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            clipboard: Vec::new(),
        }
    }

    fn job(
        &mut self,
        ctx: &egui::Context,
        label: &str,
        work: impl FnOnce() -> Result<Job> + Send + 'static,
    ) {
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
        self.status = label.into();
        self.pending = Some(rx);
    }

    fn scan(&mut self, ctx: &egui::Context, folder: PathBuf) {
        self.job(ctx, "Scanning sample folder…", move || {
            let files = storage::scan(&folder)?;
            Ok(Job::Scanned(folder, files))
        });
    }

    pub fn persist_preferences(&mut self) {
        if let Some(path) = storage::preferences_path() {
            let result = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .map_err(Into::into)
                .and_then(|()| storage::write(&path, &self.preferences));
            if let Err(error) = result {
                self.status = format!("Could not save settings: {error}");
            }
        }
    }

    pub fn apply_binding(&mut self, action: Action, binding: Binding) {
        self.preferences
            .shortcuts
            .retain(|_, current| *current != binding);
        self.preferences.shortcuts.insert(action, binding);
        self.binding = None;
        self.persist_preferences();
    }

    pub fn import(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>, target: ImportTarget) {
        if paths.is_empty() {
            return;
        }
        let estimate = self.session.end() == 0 && matches!(target, ImportTarget::NewTracks { .. });
        let mut cache = self.audio.clone();
        self.job(ctx, "Reading audio…", move || {
            let mut imported = Vec::new();
            let mut errors = Vec::new();
            let mut remaining = audio::MAX_PROJECT_AUDIO
                .saturating_sub(cache.values().map(|file| file.frames.len()).sum());
            for path in paths {
                if let Some(file) = cache.get(&path) {
                    imported.push((path, file.clone()));
                    continue;
                }
                match audio::decode(&path, remaining) {
                    Ok(file) => {
                        remaining -= file.frames.len();
                        let file = Arc::new(file);
                        cache.insert(path.clone(), file.clone());
                        imported.push((path, file));
                    }
                    Err(error) => errors.push(format!("{}: {error}", name(&path))),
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

    pub fn store_undo(&mut self) {
        self.group.clear();
        self.drag = None;
        self.undo.push(self.session.clone());
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    pub fn update_mix(&mut self) {
        if self.playing {
            self.start();
        }
    }

    fn set_tempo(&mut self, guess: Option<Tempo>) {
        if let Some(guess) = guess {
            self.session.bpm = guess.bpm;
            self.session.anchor = guess.first_beat;
            self.status = format!("Estimated tempo {:.2} BPM", guess.bpm);
        } else {
            self.status =
                "Tempo unclear. Editing is ready. Set BPM manually to align the beat grid.".into();
        }
    }

    pub fn poll(&mut self) {
        if self.beat_playing {
            self.beat_position = self.output.as_ref().and_then(Output::position).unwrap_or(0);
        }
        if self.playing {
            if let Some(position) = self.output.as_ref().and_then(Output::position) {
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
            Err(error) => self.status = error.to_string(),
            Ok(Job::Imported(files, errors, guess, target)) => {
                let mut errors = errors;
                let mut frame = match target {
                    ImportTarget::NewTracks { frame } | ImportTarget::Track { frame, .. } => frame,
                };
                let mut imported = false;
                let mut estimate = guess;
                for (path, file) in files {
                    let length = file.frames.len();
                    if frame + length > MAX_FRAMES {
                        errors.push(format!(
                            "{}: Clip would exceed the 30-minute timeline",
                            name(&path)
                        ));
                        continue;
                    }
                    if !imported {
                        self.store_undo();
                        self.status = "Audio imported".into();
                        imported = true;
                    }
                    let row = match target {
                        ImportTarget::NewTracks { .. } => self.session.tracks.len(),
                        ImportTarget::Track { row, .. } => row,
                    };
                    self.audio.insert(path.clone(), file);
                    self.insert(
                        Clip {
                            path,
                            start: 0,
                            offset: 0,
                            length,
                        },
                        row,
                        frame,
                    );
                    if let Some(mut found) = estimate.take() {
                        found.first_beat += frame;
                        self.set_tempo(Some(found));
                    }
                    if matches!(target, ImportTarget::Track { .. }) {
                        frame += length;
                    }
                }
                if imported {
                    self.update_mix();
                }
                if !errors.is_empty() {
                    self.status = errors.join(" · ");
                }
            }
            Ok(Job::Preview(path, file)) => {
                self.status = format!("Previewing {}", name(&path));
                let mut track = Track::new(name(&path), 0);
                track.clips.push(Clip {
                    path: path.clone(),
                    start: 0,
                    offset: 0,
                    length: file.frames.len(),
                });
                let audio = Library::from([(path, file)]);
                let mix = Mix::new(
                    &Session {
                        tracks: vec![track],
                        ..Session::default()
                    },
                    &audio,
                );
                self.pause();
                if let Some(output) = self.output() {
                    output.preview(mix);
                }
            }
            Ok(Job::Opened(path, session, audio)) => {
                self.reset();
                self.audio = audio;
                self.session = session;
                self.path = Some(path);
                self.status = "Project opened".into();
            }
            Ok(Job::Scanned(folder, files)) => {
                self.status = format!("{} samples", files.len());
                self.samples = files;
                self.sample = None;
                self.preferences.folder = Some(folder);
                self.persist_preferences();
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
                self.status = "Sample added to pattern".into();
            }
            Ok(Job::Exported(path)) => self.status = format!("Exported {}", name(&path)),
        }
    }

    fn output(&mut self) -> Option<&mut Output> {
        if self.output.is_none() {
            match Output::open() {
                Ok(output) => self.output = Some(output),
                Err(error) => self.status = format!("Audio output unavailable: {error}"),
            }
        }
        self.output.as_mut()
    }

    fn start(&mut self) {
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

    fn pause(&mut self) {
        self.playing = false;
        self.beat_playing = false;
        self.beat_position = 0;
        if let Some(output) = &mut self.output {
            output.stop();
        }
    }

    pub fn allow_discard(&self) -> bool {
        !self.dirty
            || rfd::MessageDialog::new()
                .set_title("Unsaved project")
                .set_description("Discard unsaved changes?")
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show()
                == rfd::MessageDialogResult::Ok
    }

    fn reset(&mut self) {
        self.pause();
        self.session = Session::default();
        self.audio.clear();
        self.undo.clear();
        self.redo.clear();
        self.selected = None;
        self.clipboard.clear();
        self.range = None;
        self.range_start = None;
        self.track = 0;
        self.cursor = 0;
        self.view_start = 0;
        self.drag = None;
        self.group.clear();
        self.path = None;
        self.dirty = false;
    }

    pub fn snap(&self, frame: usize) -> usize {
        if self.preferences.snap {
            tempo::snap(frame, self.session.bpm, self.session.anchor)
        } else {
            frame
        }
    }

    fn insert(&mut self, mut clip: Clip, track: usize, start: usize) {
        clip.start = start.min(MAX_FRAMES - clip.length);
        if track >= self.session.tracks.len() {
            self.session
                .tracks
                .push(Track::new(name(&clip.path), track));
        }
        self.track = track;
        let clips = &mut self.session.tracks[track].clips;
        let id = (track, clips.len());
        self.selected = Some(id);
        clips.push(clip);
    }

    pub fn clip(&self, (row, index): ClipId) -> &Clip {
        &self.session.tracks[row].clips[index]
    }

    pub fn clip_at(&self, row: usize, frame: usize) -> Option<ClipId> {
        self.session
            .tracks
            .get(row)?
            .clips
            .iter()
            .enumerate()
            .rev()
            .find(|(_, clip)| clip.start <= frame && frame < clip.end())
            .map(|(index, _)| (row, index))
    }

    fn clip_to_split(&self) -> Option<ClipId> {
        let spans_cursor = |&id: &ClipId| {
            let clip = self.clip(id);
            clip.start < self.cursor && self.cursor < clip.end()
        };
        self.selected
            .filter(spans_cursor)
            .or_else(|| self.clip_at(self.track, self.cursor).filter(spans_cursor))
    }

    pub fn can_edit(&self, action: Action) -> bool {
        if self.pending.is_some() {
            return false;
        }
        let has_audio = self.range.map_or(self.selected.is_some(), |(from, to)| {
            self.session.tracks.get(self.track).is_some_and(|track| {
                track
                    .clips
                    .iter()
                    .any(|clip| clip.start < to && clip.end() > from)
            })
        });
        match action {
            Action::Cut | Action::Copy => has_audio,
            Action::Paste => !self.clipboard.is_empty(),
            Action::Split => self.clip_to_split().is_some(),
            Action::Crop => self.range.is_some() && has_audio,
            Action::RippleDelete => self.range.is_some(),
            _ => true,
        }
    }

    pub fn pick_clips(&mut self, row: usize, clip: Option<usize>, extend: bool) {
        self.track = row;
        self.range = None;
        if !extend {
            self.group.clear();
            self.selected = clip.map(|index| (row, index));
            return;
        }
        let mut ids = self.moving_clips();
        let candidates: Vec<_> = match clip {
            Some(index) => vec![(row, index)],
            None => (0..self.session.tracks[row].clips.len())
                .map(|index| (row, index))
                .collect(),
        };
        let remove = candidates.iter().all(|id| ids.contains(id));
        for id in candidates {
            if remove {
                ids.remove(&id);
            } else {
                ids.insert(id);
            }
        }
        self.selected = ids
            .iter()
            .find(|id| id.0 == row)
            .copied()
            .or_else(|| ids.first().copied());
        self.group = ids;
    }

    pub fn moving_clips(&self) -> BTreeSet<ClipId> {
        self.group.iter().copied().chain(self.selected).collect()
    }

    pub fn plan_clip_move(
        &self,
        anchor: ClipId,
        rows: isize,
        frames: isize,
        magnet: Option<usize>,
    ) -> MoveBy {
        let ids = self.moving_clips();
        let min_row = ids.first().map_or(anchor.0, |id| id.0);
        let max_row = ids.last().map_or(anchor.0, |id| id.0);
        let first = ids.iter().map(|&id| self.clip(id).start).min().unwrap_or(0);
        let last = ids
            .iter()
            .map(|&id| self.clip(id).end())
            .max()
            .unwrap_or(MAX_FRAMES);
        let min_frames = -(first as isize);
        let max_frames = (MAX_FRAMES - last) as isize;
        let mut result = MoveBy {
            rows: rows.clamp(
                -(min_row as isize),
                (self.session.tracks.len() - 1 - max_row) as isize,
            ),
            frames: frames.clamp(min_frames, max_frames),
            guide: None,
        };
        if let Some(tolerance) = magnet {
            let clip = self.clip(anchor);
            let start = (clip.start as isize + result.frames) as usize;
            let end = (clip.end() as isize + result.frames) as usize;
            let beat = self.snap(start);
            let mut best = tolerance.saturating_add(1);
            let mut align = |target: usize, edge: usize| {
                let distance = target.abs_diff(edge);
                let candidate = result.frames + target as isize - edge as isize;
                if distance < best && (min_frames..=max_frames).contains(&candidate) {
                    best = distance;
                    result.guide = Some(target);
                    Some(candidate)
                } else {
                    None
                }
            };
            let mut snapped = align(beat, start);
            let ids = &ids;
            for target in
                std::iter::once(self.cursor).chain(self.session.tracks.iter().enumerate().flat_map(
                    |(row, track)| {
                        track
                            .clips
                            .iter()
                            .enumerate()
                            .filter(move |(index, _)| !ids.contains(&(row, *index)))
                            .flat_map(|(_, clip)| [clip.start, clip.end()])
                    },
                ))
            {
                if let Some(candidate) = align(target, start) {
                    snapped = Some(candidate);
                }
                if let Some(candidate) = align(target, end) {
                    snapped = Some(candidate);
                }
            }
            if let Some(snapped) = snapped {
                result.frames = snapped;
            }
        }
        result
    }

    pub fn apply_clip_move(&mut self, anchor: ClipId, movement: MoveBy) {
        if movement.rows == 0 && movement.frames == 0 {
            return;
        }
        let ids = self.moving_clips();
        let mut clips = Vec::with_capacity(ids.len());
        self.store_undo();
        for &(row, index) in ids.iter().rev() {
            let clip = self.session.tracks[row].clips.remove(index);
            clips.push(((row, index), clip));
        }
        let mut active = None;
        for (id, clip) in clips.into_iter().rev() {
            let at = (clip.start as isize + movement.frames) as usize;
            let row = (id.0 as isize + movement.rows) as usize;
            let moved = (row, self.session.tracks[row].clips.len());
            self.insert(clip, row, at);
            self.group.insert(moved);
            if id == anchor {
                active = Some(moved);
            }
        }
        self.selected = active;
        if let Some((row, _)) = active {
            self.track = row;
        }
        self.update_mix();
    }

    pub fn zoom_timeline(&mut self, factor: f32, pointer_offset: Option<f32>) {
        let zoom = (self.zoom * factor).clamp(MIN_TIMELINE_ZOOM, MAX_TIMELINE_ZOOM);
        if zoom == self.zoom {
            return;
        }
        let rate = f64::from(crate::tempo::SAMPLE_RATE);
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
            output.update_loop(self.session.pattern.audition(&self.audio, self.session.bpm));
        }
    }

    pub fn restart_beat(&mut self) {
        if self.beat_playing {
            self.start_beat();
        }
    }

    fn start_beat(&mut self) {
        let mask = u64::MAX >> (64 - self.session.pattern.bars * beat::STEPS_PER_BAR);
        if self
            .session
            .pattern
            .lanes
            .iter()
            .all(|lane| lane.steps & mask == 0 || lane.mute)
        {
            self.pause();
            self.status = "Enable a step to play the pattern".into();
            return;
        }
        let mix = self.session.pattern.audition(&self.audio, self.session.bpm);
        if let Some(output) = self.output() {
            output.play(mix, 0, true);
            self.beat_playing = true;
        }
    }

    fn selected_clips(&self) -> Vec<Clip> {
        if let Some((from, to)) = self.range {
            return self
                .session
                .tracks
                .get(self.track)
                .into_iter()
                .flat_map(|t| &t.clips)
                .filter_map(|clip| clip.slice(from, to))
                .map(|mut clip| {
                    clip.start -= from;
                    clip
                })
                .collect();
        }
        self.selected
            .into_iter()
            .map(|(track, index)| {
                let mut clip = self.session.tracks[track].clips[index].clone();
                clip.start = 0;
                clip
            })
            .collect()
    }

    fn paste_clips(&mut self, clips: Vec<Clip>, start: usize) {
        if clips.is_empty() || clips.iter().any(|clip| start + clip.end() > MAX_FRAMES) {
            return;
        }
        self.store_undo();
        self.range = None;
        for clip in clips {
            let at = start + clip.start;
            self.insert(clip, self.track, at);
        }
        self.update_mix();
    }

    fn remove_selection(&mut self, action: Action) {
        if let Some((from, to)) = self.range {
            let Some(track) = self.session.tracks.get(self.track) else {
                return;
            };
            let mut clips = Vec::new();
            for clip in &track.clips {
                if action == Action::Crop {
                    clips.extend(clip.slice(from, to));
                } else {
                    clips.extend(clip.slice(0, from));
                    clips.extend(clip.slice(to, MAX_FRAMES).map(|mut tail| {
                        if action == Action::RippleDelete {
                            tail.start -= to - from;
                        }
                        tail
                    }));
                }
            }
            self.store_undo();
            self.session.tracks[self.track].clips = clips;
            self.selected = None;
            self.range = None;
            self.update_mix();
        } else if matches!(action, Action::Delete | Action::Cut)
            && let Some((t, i)) = self.selected.take()
        {
            self.store_undo();
            self.session.tracks[t].clips.remove(i);
            self.update_mix();
        }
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

    fn save(&mut self, save_as: bool) {
        let path = if save_as || self.path.is_none() {
            rfd::FileDialog::new()
                .set_file_name("Untitled.wave")
                .add_filter("WaveRust project", &["wave"])
                .save_file()
        } else {
            self.path.clone()
        };
        if let Some(path) = path {
            if self.is_audio_path(&path) {
                self.status = "Choose a destination outside the project source files".into();
                return;
            }
            match storage::save(&path, &self.session) {
                Ok(()) => {
                    self.status = format!("Saved {}", name(&path));
                    self.path = Some(path);
                    self.dirty = false;
                }
                Err(error) => self.status = format!("Could not save project: {error}"),
            }
        }
    }

    pub fn run(&mut self, ctx: &egui::Context, action: Action) {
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
                if let Some(paths) = rfd::FileDialog::new()
                    .add_filter("Audio", audio::EXTENSIONS)
                    .pick_files()
                {
                    self.import(ctx, paths, ImportTarget::NewTracks { frame: 0 });
                }
            }
            Action::Open => {
                if self.allow_discard()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("WaveRust project", &["wave"])
                        .pick_file()
                {
                    self.job(ctx, "Opening project…", move || {
                        let (session, audio) = storage::open(&path)?;
                        Ok(Job::Opened(path, session, audio))
                    });
                }
            }
            Action::New => {
                if self.allow_discard() {
                    self.reset();
                    self.status = "New project".into();
                }
            }
            Action::Save => self.save(false),
            Action::SaveAs => self.save(true),
            Action::Export => {
                if self.session.end() > 0
                    && let Some(path) = rfd::FileDialog::new()
                        .set_file_name("Mix.wav")
                        .add_filter("WAV audio", &["wav"])
                        .save_file()
                {
                    if self.is_audio_path(&path) || self.path.as_ref() == Some(&path) {
                        self.status =
                            "Choose a destination outside the project source files".into();
                        return;
                    }
                    let mix = Mix::new(&self.session, &self.audio);
                    self.job(ctx, "Rendering WAV…", move || {
                        audio::export(&path, &mix)?;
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
                self.track = self.session.tracks.len();
                self.selected = None;
                self.session
                    .tracks
                    .push(Track::new(format!("Audio {}", self.track + 1), self.track));
            }
            Action::RemoveTrack => {
                if self.track < self.session.tracks.len() {
                    self.store_undo();
                    self.session.tracks.remove(self.track);
                    self.range = None;
                    self.track = self.track.min(self.session.tracks.len().saturating_sub(1));
                    self.selected = None;
                    self.update_mix();
                }
            }
            Action::Split | Action::TrimStart | Action::TrimEnd => {
                let target = if action == Action::Split {
                    self.clip_to_split()
                } else {
                    self.selected
                };
                if let Some((t, i)) = target {
                    let mut clip = self.session.tracks[t].clips[i].clone();
                    if let Some(right) = clip.split(self.cursor) {
                        self.store_undo();
                        let clips = &mut self.session.tracks[t].clips;
                        clips[i] = if action == Action::TrimStart {
                            right.clone()
                        } else {
                            clip
                        };
                        if action == Action::Split {
                            clips.insert(i + 1, right);
                            self.selected = Some((t, i + 1));
                            self.track = t;
                            self.range = None;
                            self.status = "Clip split".into();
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
                    self.status = "Audio cut".into();
                }
                self.remove_selection(action);
            }
            Action::Copy => {
                let clips = self.selected_clips();
                if !clips.is_empty() {
                    self.clipboard = clips;
                    self.status = "Audio copied".into();
                }
            }
            Action::Paste => self.paste_clips(self.clipboard.clone(), self.snap(self.cursor)),
            Action::Duplicate => {
                if let Some(end) = self.range.map(|(_, end)| end).or_else(|| {
                    self.selected
                        .map(|(t, i)| self.session.tracks[t].clips[i].end())
                }) {
                    self.paste_clips(self.selected_clips(), end);
                }
            }
            Action::RangeTool => self.range_tool = !self.range_tool,
            Action::ClearRange => {
                self.range = None;
                self.group.clear();
                self.drag = None;
            }
            Action::Undo | Action::Redo => {
                let (from, to) = if action == Action::Undo {
                    (&mut self.undo, &mut self.redo)
                } else {
                    (&mut self.redo, &mut self.undo)
                };
                if let Some(previous) = from.pop() {
                    to.push(std::mem::replace(&mut self.session, previous));
                    self.track = self.track.min(self.session.tracks.len().saturating_sub(1));
                    self.selected = None;
                    self.group.clear();
                    self.drag = None;
                    self.range = None;
                    self.dirty = true;
                    self.refresh_beat();
                    self.update_mix();
                }
            }
            Action::Analyze => {
                let clip = self
                    .selected
                    .map(|(t, i)| &self.session.tracks[t].clips[i])
                    .or_else(|| self.session.tracks.iter().flat_map(|t| &t.clips).next());
                if let Some(clip) = clip
                    && let Some(audio) = self.audio.get(&clip.path)
                {
                    let audio = audio.clone();
                    let (offset, end, start) = (clip.offset, clip.offset + clip.length, clip.start);
                    self.job(ctx, "Detecting beat…", move || {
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
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.scan(ctx, folder);
                }
            }
            Action::Insert if self.beat_mode => {
                if self.sample.is_some() {
                    self.run(ctx, Action::BeatSample);
                }
            }
            Action::Insert => {
                if let Some(path) = self.sample.clone() {
                    self.import(
                        ctx,
                        vec![path],
                        ImportTarget::Track {
                            row: self.track,
                            frame: self.snap(self.cursor),
                        },
                    );
                }
            }
            Action::Preview => {
                if let Some(path) = self.sample.clone() {
                    let existing = self.audio.get(&path).cloned();
                    self.job(ctx, "Loading preview…", move || {
                        let file = match existing {
                            Some(file) => file,
                            None => Arc::new(audio::decode(&path, MAX_FRAMES)?),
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
                    self.status = "Remove the current pattern lanes before loading the kit".into();
                    return;
                }
                let lanes = Pattern::kit();
                self.store_undo();
                for lane in &lanes {
                    if let Some(sound) = beat::built_in(&lane.sample) {
                        self.audio.insert(lane.sample.clone(), Arc::new(sound));
                    }
                }
                self.session.pattern = Pattern { bars: 1, lanes };
            }
            Action::BeatSample => {
                if self.session.pattern.lanes.len() == beat::MAX_LANES {
                    return;
                }
                let chosen = self.sample.clone().or_else(|| {
                    rfd::FileDialog::new()
                        .add_filter("Audio", audio::EXTENSIONS)
                        .pick_file()
                });
                if let Some(path) = chosen {
                    let cached = self.audio.get(&path).cloned();
                    let remaining = audio::MAX_PROJECT_AUDIO
                        .saturating_sub(self.audio.values().map(|a| a.frames.len()).sum());
                    self.job(ctx, "Reading drum sample…", move || {
                        let file = match cached {
                            Some(file) => file,
                            None => Arc::new(audio::decode(&path, remaining)?),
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
                    self.status = "Enable steps before placing the pattern".into();
                    return;
                }
                self.pause();
                self.store_undo();
                self.track = self.session.tracks.len();
                self.session.tracks.extend(tracks);
                self.selected = Some((self.track, 0));
                self.range = None;
                self.view_start =
                    start.saturating_sub(tempo::beat_frames(self.session.bpm) as usize);
                self.beat_mode = false;
                self.status = "Pattern placed on new audio tracks".into();
            }
            Action::NudgeLeft | Action::NudgeRight | Action::NudgeBack | Action::NudgeForward => {
                if !self.beat_mode
                    && self.range.is_none()
                    && self.drag.is_none()
                    && let Some(anchor) = self.selected
                {
                    let unit = crate::tempo::SAMPLE_RATE as isize / 1000;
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
                    let rate = tempo::SAMPLE_RATE as f32;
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

pub fn name(path: &Path) -> String {
    path.file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copying_and_ripple_deleting_a_range_preserve_source_offsets() {
        let ctx = egui::Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        let mut track = Track::new("Take".into(), 0);
        track.clips.push(Clip {
            path: PathBuf::from("take.wav"),
            start: 20,
            offset: 100,
            length: 60,
        });
        studio.session.tracks.push(track);
        studio.select_range(30, 50);
        studio.run(&ctx, Action::Copy);
        assert_eq!(
            (
                studio.clipboard[0].start,
                studio.clipboard[0].offset,
                studio.clipboard[0].length
            ),
            (0, 110, 20)
        );
        studio.run(&ctx, Action::RippleDelete);
        let clips = &studio.session.tracks[0].clips;
        assert_eq!(
            (clips[0].start, clips[0].offset, clips[0].length),
            (20, 100, 10)
        );
        assert_eq!(
            (clips[1].start, clips[1].offset, clips[1].length),
            (30, 130, 30)
        );
        studio.run(&ctx, Action::Undo);
        assert_eq!(studio.session.tracks[0].clips[0].length, 60);
    }

    #[test]
    fn kit_round_trips_as_editable_pattern_and_audio_tracks() -> Result<()> {
        let ctx = egui::Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        studio.run(&ctx, Action::LoadKit);
        studio.run(&ctx, Action::PlaceBeat);
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("beat.wave");
        storage::save(&path, &studio.session)?;
        let (reopened, audio) = storage::open(&path)?;
        assert_eq!(reopened.pattern.lanes.len(), 3);
        assert_eq!(reopened.tracks.len(), 3);
        let mix = Mix::new(&reopened, &audio);
        let mut intro = [[0.0; 2]; 512];
        mix.render(0, &mut intro);
        assert!(intro.iter().any(|frame| frame[0].abs() > 0.1));
        Ok(())
    }
    #[test]
    fn moves_two_tracks_as_one_edit_and_preserves_sample_alignment() {
        let ctx = egui::Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        let make_clip = |start, offset, length| Clip {
            path: PathBuf::from("sample.wav"),
            start,
            offset,
            length,
        };
        let mut reference = Track::new("Reference".into(), 0);
        reference.clips.push(make_clip(8_000, 0, 1000));
        let mut first = Track::new("First".into(), 1);
        first.clips.push(make_clip(2_000, 211, 500));
        let mut second = Track::new("Second".into(), 2);
        second.clips.push(make_clip(2_123, 19, 400));
        studio.session.tracks = vec![reference, first, second];
        studio.pick_clips(1, None, true);
        studio.pick_clips(2, None, true);
        let movement = studio.plan_clip_move((1, 0), 0, 5_530, Some(40));
        assert_eq!(movement.guide, Some(8_000));
        studio.apply_clip_move((1, 0), movement);
        assert_eq!(studio.clip((1, 0)).end(), 8_000);
        assert_eq!(studio.clip((2, 0)).start, 7_623);
        assert_eq!(studio.clip((1, 0)).offset, 211);
        assert_eq!(studio.clip((2, 0)).offset, 19);
        studio.run(&ctx, Action::NudgeRight);
        assert_eq!(studio.clip((2, 0)).start, 7_671);
        studio.run(&ctx, Action::Undo);
        studio.run(&ctx, Action::Undo);
        assert_eq!(studio.clip((1, 0)).start, 2_000);
        assert_eq!(studio.clip((2, 0)).start, 2_123);
    }
}
