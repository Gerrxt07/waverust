use crate::{
    Studio,
    jobs::{Job, spawn_job},
};
use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const INTERVAL: Duration = Duration::from_secs(30);

pub(crate) struct Recovery {
    path: Option<PathBuf>,
    next: Instant,
}

impl Default for Recovery {
    fn default() -> Self {
        Self {
            path: None,
            next: Instant::now() + INTERVAL,
        }
    }
}

fn directory() -> Option<PathBuf> {
    Some(
        waverust_storage::preferences_path()?
            .parent()?
            .join("Recovery"),
    )
}

pub(crate) fn latest() -> Option<PathBuf> {
    std::fs::read_dir(directory()?)
        .ok()?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            if path.extension()?.to_str()? != "wave" || !entry.file_type().ok()?.is_file() {
                return None;
            }
            Some((entry.metadata().ok()?.modified().ok()?, path))
        })
        .max()
        .map(|(_, path)| path)
}

impl Studio {
    pub fn autosave_delay(&self) -> Option<Duration> {
        (self.preferences.autosave && self.dirty && self.pending.is_none())
            .then(|| self.recovery.next.saturating_duration_since(Instant::now()))
    }

    pub fn autosave(&mut self) {
        let now = Instant::now();
        if !self.preferences.autosave
            || !self.dirty
            || self.pending.is_some()
            || now < self.recovery.next
        {
            return;
        }
        self.recovery.next = now + INTERVAL;
        let Some(folder) = directory() else { return };
        let path = self
            .recovery
            .path
            .get_or_insert_with(|| {
                let time = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos();
                folder.join(format!("Recovery-{}-{time}.wave", std::process::id()))
            })
            .clone();
        let session = self.session.clone();
        let master_db = self.preferences.master_db;
        self.pending = Some(spawn_job(&self.notifier, move || {
            std::fs::create_dir_all(folder)?;
            waverust_storage::project::save_with_options(&path, &session, master_db, false)?;
            Ok(Job::Autosaved)
        }));
    }

    pub(crate) fn preserve_recovery(&mut self) {
        self.recovery.path = None;
    }

    pub(crate) fn clear_recovery(&mut self) {
        if let Some(path) = self.recovery.path.take() {
            let _ = std::fs::remove_file(path);
        }
        self.recovery.next = Instant::now() + INTERVAL;
    }
}
