use crate::{
    audio::{self, Output, Result},
    beat::{self, Lane, Pattern},
    preferences::{Action, Binding, Preferences},
    session::{Audio, Clip, Library, MAX_FRAMES, Mix, Session, Track},
    storage,
    tempo::{self, Tempo},
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
};

pub enum Job {
    Imported(
        Vec<(PathBuf, Arc<Audio>)>,
        Vec<String>,
        Option<Tempo>,
        Option<(usize, usize)>,
    ),
    Preview(PathBuf, Arc<Audio>),
    Opened(PathBuf, Session, Library),
    Scanned(PathBuf, Vec<PathBuf>),
    Detected(Option<Tempo>),
    Exported(PathBuf),
    BeatSample(PathBuf, Arc<Audio>),
}

pub struct Studio {
    pub session: Session,
    pub audio: Library,
    pub preferences: Preferences,
    pub selected: Option<(usize, usize)>,
    pub track: usize,
    pub cursor: usize,
    pub zoom: f32,
    pub view_start: usize,
    pub drag: Option<(usize, usize, f32)>,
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
        preferences.migrate_palette();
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
            view_start: 0,
            drag: None,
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

    pub fn import(
        &mut self,
        ctx: &egui::Context,
        paths: Vec<PathBuf>,
        target: Option<(usize, usize)>,
    ) {
        if paths.is_empty() {
            return;
        }
        let estimate = self.session.end() == 0 && target.is_none();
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
                    .first()
                    .and_then(|(_, file)| tempo::detect(&file.frames))
            } else {
                None
            };
            Ok(Job::Imported(imported, errors, guess, target))
        });
    }

    pub fn store_undo(&mut self) {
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
            self.status = format!("Estimated tempo {:.1} BPM", guess.bpm);
        } else {
            self.status = "No steady beat detected. Set BPM by hand.".into();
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
                if !files.is_empty() {
                    self.store_undo();
                    for (path, file) in files {
                        let length = file.frames.len();
                        self.audio.insert(path.clone(), file);
                        let (track, start) = target.unwrap_or((self.session.tracks.len(), 0));
                        self.insert(
                            Clip {
                                path,
                                start: 0,
                                offset: 0,
                                length,
                            },
                            track,
                            start,
                        );
                    }
                    self.status = "Audio imported".into();
                    if guess.is_some() {
                        self.set_tempo(guess);
                    }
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
        self.selected = Some((track, clips.len()));
        clips.push(clip);
    }

    pub fn move_clip(&mut self, from: (usize, usize), track: usize, frame: usize) {
        let (row, index) = from;
        let current = &self.session.tracks[row].clips[index];
        let frame = self.snap(frame).min(MAX_FRAMES - current.length);
        if row == track && frame == current.start {
            return;
        }
        self.store_undo();
        let clip = self.session.tracks[row].clips.remove(index);
        self.insert(clip, track, frame);
        self.update_mix();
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
                Action::Play | Action::Stop | Action::Settings | Action::ZoomIn | Action::ZoomOut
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
                    self.import(ctx, paths, None);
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
                if let Some((t, i)) = self.selected {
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
                        }
                        self.update_mix();
                    }
                }
            }
            Action::Delete | Action::Cut | Action::Crop | Action::RippleDelete => {
                if action == Action::Cut {
                    self.clipboard = self.selected_clips();
                }
                self.remove_selection(action);
            }
            Action::Copy => self.clipboard = self.selected_clips(),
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
                    self.import(ctx, vec![path], Some((self.track, self.snap(self.cursor))));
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
            Action::ZoomIn => self.zoom = (self.zoom * 1.4).min(1800.0),
            Action::ZoomOut => self.zoom = (self.zoom / 1.4).max(4.0),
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
}
