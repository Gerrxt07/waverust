pub mod commands;
mod download;
pub mod editing;
pub mod effects;
pub mod events;
mod export;
pub mod jobs;
mod merge;
pub mod playback;
pub mod ports;
mod recovery;
mod sample_builder;
pub mod spectrogram;
pub mod state;
mod stems;

pub use events::AppEvent;
pub use export::ExportScope;
pub use jobs::{ImportTarget, Job};
pub use ports::{
    AudioOpener, DialogService, FnNotifier, NoopDialogs, NoopNotifier, RepaintNotifier,
};
pub use state::{ClipDrag, FadeSide, MAX_TIMELINE_ZOOM, MIN_TIMELINE_ZOOM, MoveBy, Studio};

pub mod maintenance;
mod transients;

mod daw;
