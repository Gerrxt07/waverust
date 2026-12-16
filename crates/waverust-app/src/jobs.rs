use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use waverust_audio::Result;
use waverust_core::{Audio, Library, Session};
use waverust_dsp::Tempo;

use crate::ports::RepaintNotifier;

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
