use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
    mpsc,
};
use waverust_audio::Result;
use waverust_core::{Audio, Clip, Library, Session, TrackId};
use waverust_dsp::Tempo;

use crate::ports::RepaintNotifier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportTarget {
    NewTracks { frame: usize },
    Track { row: usize, frame: usize },
}

pub enum Job {
    SampleIndex(Vec<PathBuf>),
    PaintSample(PathBuf, Arc<Audio>),
    VstLoaded {
        track: TrackId,
        effect: waverust_core::model::VstEffect,
    },
    Transients {
        original: Clip,
        positions: Vec<usize>,
    },
    KickLoaded {
        original: Clip,
        path: PathBuf,
        audio: Arc<Audio>,
        mute_source: bool,
    },
    MaintenanceOpened,
    MaintenanceDone,
    UpdateChecked(waverust_storage::updates::Release),
    Imported(
        Vec<(PathBuf, Arc<Audio>)>,
        Vec<String>,
        Option<Tempo>,
        ImportTarget,
        Option<tempfile::TempDir>,
    ),
    SampleLoaded(PathBuf, Arc<Audio>),
    Opened(Option<PathBuf>, Session, Library, bool, Option<f32>),
    Autosaved,
    Detected(Option<Tempo>),
    Spectrogram(crate::spectrogram::Spectrogram),
    ExportReady(crate::export::PreparedExport),
    PortableSaved(PathBuf),
    ClipsMerged {
        track: TrackId,
        clips: Vec<Clip>,
        source: waverust_storage::codec::ManagedSource,
        audio: Arc<Audio>,
    },
    StemsSeparated {
        original: Clip,
        directory: tempfile::TempDir,
        stems: [(PathBuf, Arc<Audio>); 4],
    },
    ClipStretched {
        original: Clip,
        parameters: waverust_core::model::StretchSource,
        source: waverust_storage::codec::ManagedSource,
        audio: Arc<Audio>,
    },
    ClipRendered {
        original: Clip,
        path: PathBuf,
        wav: waverust_storage::codec::PreparedAudio,
        audio: Arc<Audio>,
    },
}

#[derive(Default)]
pub struct JobProgress {
    stopped: AtomicBool,
    fraction: AtomicU32,
}

impl JobProgress {
    pub fn report(&self, done: usize, total: usize) -> Result<()> {
        self.report_fraction(done as f32 / total.max(1) as f32)
    }

    pub fn report_fraction(&self, fraction: f32) -> Result<()> {
        self.fraction
            .store(fraction.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.check()
    }

    pub fn check(&self) -> Result<()> {
        if self.stopped.load(Ordering::Acquire) {
            Err("Operation cancelled".into())
        } else {
            Ok(())
        }
    }

    pub fn cancel(&self) {
        self.stopped.store(true, Ordering::Release);
    }

    pub fn fraction(&self) -> f32 {
        f32::from_bits(self.fraction.load(Ordering::Relaxed))
    }
}

pub fn spawn_job(
    notifier: &Arc<dyn RepaintNotifier>,
    work: impl FnOnce() -> Result<Job> + Send + 'static,
) -> mpsc::Receiver<Result<Job>> {
    let (tx, rx) = mpsc::channel();
    let notifier = Arc::clone(notifier);
    std::thread::spawn(move || {
        let _ = tx.send(work());
        notifier.notify();
    });
    rx
}
