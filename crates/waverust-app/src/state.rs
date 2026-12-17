use crate::{
    events::AppEvent,
    jobs::{Job, spawn_job},
    ports::{AudioOpener, RepaintNotifier, noop_notifier, null_audio_opener},
};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{Arc, mpsc},
};
use waverust_audio::{AudioEngine, Output, Result};
use waverust_core::{Clip, ClipId, Library, Preferences, SAMPLE_RATE, Session, TrackId};
use waverust_storage as storage;

pub const MIN_TIMELINE_ZOOM: f32 = 0.05;
pub const MAX_TIMELINE_ZOOM: f32 = SAMPLE_RATE as f32 * 12.0;

pub struct ClipDrag {
    pub anchor: ClipId,
    pub press_frame: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveBy {
    pub frames: isize,
    pub rows: isize,
    pub guide: Option<usize>,
    pub new_track: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeSide {
    In,
    Out,
}

pub struct Studio {
    pub session: Session,
    pub audio: Library,
    pub preferences: Preferences,
    pub selected: Option<ClipId>,
    pub track: Option<TrackId>,
    pub cursor: usize,
    pub zoom: f32,
    pub timeline_width: f32,
    pub view_start: usize,
    pub follow_playhead: bool,
    pub drag: Option<ClipDrag>,
    pub group: BTreeSet<ClipId>,
    pub status: String,
    pub settings: bool,
    pub spectrogram: Option<Arc<crate::spectrogram::Spectrogram>>,
    pub binding: Option<waverust_core::Action>,
    pub path: Option<PathBuf>,
    pub playing: bool,
    pub dirty: bool,
    pub drag_free: bool,
    pub track_drag: Option<TrackId>,
    pub fade_drag: Option<(ClipId, FadeSide, isize)>,
    pub drop_cancelled: bool,
    pub range: Option<(usize, usize)>,
    pub range_start: Option<usize>,
    pub range_tool: bool,
    pub pending: Option<mpsc::Receiver<Result<Job>>>,
    pub events: Vec<AppEvent>,
    pub job_progress: Option<Arc<crate::jobs::JobProgress>>,
    pub wav_options: storage::codec::WavOptions,
    pub export_selected_track: bool,
    pub export_selected_range: bool,
    pub export_warning: Option<(PathBuf, storage::codec::PreparedWav)>,
    pub(crate) notifier: Arc<dyn RepaintNotifier>,
    pub(crate) audio_opener: AudioOpener,
    pub(crate) output: Option<Box<dyn AudioEngine>>,
    pub(crate) playback_start: usize,
    pub(crate) history: waverust_core::history::History,
    pub(crate) clipboard: Vec<Clip>,
    pub(crate) recovery: crate::recovery::Recovery,
}

impl Studio {
    pub fn new(notifier: Arc<dyn RepaintNotifier>) -> Self {
        let mut preferences: Preferences = storage::preferences_path()
            .and_then(|path| storage::read(&path).ok())
            .unwrap_or_default();
        preferences.migrate();
        waverust_core::set_audio_cache_mib(preferences.audio_cache_mib);
        let opener: AudioOpener = Box::new(|| Ok(Box::new(Output::open()?)));
        Self::with_ports(preferences, opener, notifier)
    }

    pub fn with_preferences(preferences: Preferences) -> Self {
        Self::with_ports(preferences, null_audio_opener(), noop_notifier())
    }

    pub fn with_ports(
        preferences: Preferences,
        audio_opener: AudioOpener,
        notifier: Arc<dyn RepaintNotifier>,
    ) -> Self {
        Self {
            preferences,
            session: Session::default(),
            audio: Library::new(),
            selected: None,
            track: None,
            cursor: 0,
            zoom: 96.0,
            timeline_width: 0.0,
            view_start: 0,
            follow_playhead: true,
            drag: None,
            group: BTreeSet::new(),
            status: "Ready".into(),
            settings: false,
            spectrogram: None,
            binding: None,
            path: None,
            playing: false,
            dirty: false,
            drag_free: false,
            track_drag: None,
            fade_drag: None,
            drop_cancelled: false,
            range: None,
            range_start: None,
            range_tool: false,
            pending: None,
            events: Vec::new(),
            job_progress: None,
            wav_options: Default::default(),
            export_selected_track: false,
            export_selected_range: false,
            export_warning: None,
            notifier,
            audio_opener,
            output: None,
            playback_start: 0,
            history: Default::default(),
            clipboard: Vec::new(),
            recovery: Default::default(),
        }
    }

    pub fn set_status(&mut self, status: impl Into<String>) {
        let text = status.into();
        self.status = text.clone();
        self.events.push(AppEvent::StatusChanged(text));
    }

    pub fn drain_events(&mut self) -> Vec<AppEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn job(&mut self, label: &str, work: impl FnOnce() -> Result<Job> + Send + 'static) {
        if self.pending.is_some() {
            return;
        }
        let rx = spawn_job(&self.notifier, work);
        self.set_status(label);
        self.pending = Some(rx);
    }

    pub fn controlled_job(
        &mut self,
        label: &str,
        work: impl FnOnce(Arc<crate::jobs::JobProgress>) -> Result<Job> + Send + 'static,
    ) {
        if self.pending.is_some() {
            return;
        }
        let progress = Arc::new(crate::jobs::JobProgress::default());
        let control = Arc::clone(&progress);
        self.job(label, move || work(control));
        self.job_progress = Some(progress);
    }

    pub fn finish_wav_export(&mut self, confirm: bool) {
        let Some((path, wav)) = self.export_warning.take() else {
            return;
        };
        if !confirm {
            self.set_status("Export cancelled");
            return;
        }
        match wav.persist(&path) {
            Ok(()) => {
                self.set_status(format!("Exported {}", waverust_core::display_name(&path)));
                self.events.push(AppEvent::Exported(path));
            }
            Err(error) => self.set_status(format!("Could not export WAV: {error}")),
        }
    }

    pub fn persist_preferences(&mut self) {
        if let Some(path) = storage::preferences_path() {
            let result = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .map_err(Into::into)
                .and_then(|()| storage::write(&path, &self.preferences));
            if let Err(error) = result {
                self.set_status(format!("Could not save settings: {error}"));
            }
        }
    }

    pub fn apply_binding(
        &mut self,
        action: waverust_core::Action,
        binding: waverust_core::Binding,
    ) {
        self.preferences
            .shortcuts
            .retain(|_, current| *current != binding);
        self.preferences.shortcuts.insert(action, binding);
        self.binding = None;
        self.persist_preferences();
    }

    pub fn active_track_index(&self) -> usize {
        self.track
            .and_then(|id| self.session.track_index(id))
            .unwrap_or(0)
    }

    pub fn is_track_selected(&self, track_id: TrackId) -> bool {
        self.track == Some(track_id)
            || self.group.iter().any(|&clip_id| {
                self.session.clip_location(clip_id).is_some_and(|(r, _)| {
                    self.session.tracks.get(r).is_some_and(|t| t.id == track_id)
                })
            })
    }

    pub fn clip(&self, id: ClipId) -> Option<&Clip> {
        self.session.clip(id)
    }

    pub fn clip_location(&self, id: ClipId) -> Option<(usize, usize)> {
        self.session.clip_location(id)
    }

    pub fn clip_at(&self, row: usize, frame: usize) -> Option<ClipId> {
        self.session.clip_at_row(row, frame)
    }

    pub fn reset(&mut self) {
        self.clear_recovery();
        self.export_warning = None;
        self.spectrogram = None;
        self.pause();
        self.session = Session::default();
        self.audio.clear();
        self.history = Default::default();
        self.selected = None;
        self.clipboard.clear();
        self.range = None;
        self.range_start = None;
        self.track = None;
        self.cursor = 0;
        self.view_start = 0;
        self.drag = None;
        self.drag_free = false;
        self.track_drag = None;
        self.fade_drag = None;
        self.drop_cancelled = false;
        self.group.clear();
        self.path = None;
        self.dirty = false;
    }
}
