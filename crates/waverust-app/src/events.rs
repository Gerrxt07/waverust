use std::path::PathBuf;

/// Observable application events emitted by `Studio` during command and job processing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppEvent {
    StatusChanged(String),
    ProjectOpened(PathBuf),
    ProjectSaved(PathBuf),
    AudioImported(usize),
    Exported(PathBuf),
    LibraryScanned(PathBuf, usize),
    AudioError(String),
}
