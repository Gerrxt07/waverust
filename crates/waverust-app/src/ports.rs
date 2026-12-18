use std::path::PathBuf;
use std::sync::Arc;
use waverust_audio::{AudioEngine, NullOutput, Result};

/// Platform file and confirmation dialog abstraction so application logic stays GUI-independent.
pub trait DialogService {
    fn confirm_discard(&self) -> bool;
    fn pick_audio_files(&self) -> Option<Vec<PathBuf>>;
    fn pick_audio_file(&self) -> Option<PathBuf>;
    fn pick_project_open(&self) -> Option<PathBuf>;
    fn pick_audio_folder(&self) -> Option<PathBuf> {
        None
    }
    fn pick_project_save(&self) -> Option<PathBuf>;
    fn pick_wav_export(&self) -> Option<PathBuf>;
    fn pick_clip_merge(&self) -> Option<PathBuf> {
        self.pick_wav_export()
    }
}

/// Default headless dialog implementation that declines interactive prompts.
#[derive(Default)]
pub struct NoopDialogs;

impl DialogService for NoopDialogs {
    fn confirm_discard(&self) -> bool {
        true
    }
    fn pick_audio_files(&self) -> Option<Vec<PathBuf>> {
        None
    }
    fn pick_audio_file(&self) -> Option<PathBuf> {
        None
    }
    fn pick_project_open(&self) -> Option<PathBuf> {
        None
    }
    fn pick_project_save(&self) -> Option<PathBuf> {
        None
    }
    fn pick_wav_export(&self) -> Option<PathBuf> {
        None
    }
}

/// Signal emitted when a background job completes and the UI should refresh.
pub trait RepaintNotifier: Send + Sync {
    fn notify(&self);
}

#[derive(Default)]
pub struct NoopNotifier;

impl RepaintNotifier for NoopNotifier {
    fn notify(&self) {}
}

pub struct FnNotifier<F: Fn() + Send + Sync>(pub F);

impl<F: Fn() + Send + Sync> RepaintNotifier for FnNotifier<F> {
    fn notify(&self) {
        (self.0)();
    }
}

pub type AudioOpener = Box<dyn FnMut() -> Result<Box<dyn AudioEngine>>>;

pub fn null_audio_opener() -> AudioOpener {
    Box::new(|| Ok(Box::new(NullOutput::default())))
}

pub fn noop_notifier() -> Arc<dyn RepaintNotifier> {
    Arc::new(NoopNotifier)
}
