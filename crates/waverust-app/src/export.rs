use crate::{AppEvent, DialogService, Job, Studio};
use std::path::PathBuf;
use waverust_audio::{Mix, Result};
use waverust_core::{Track, display_name};
use waverust_storage::{
    codec::PreparedAudio,
    export::{ExportEncoder, TrackExport},
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ExportScope {
    #[default]
    Mix,
    AllTracks,
    SelectedTracks,
}

impl ExportScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mix => "Mix",
            Self::AllTracks => "All tracks separately",
            Self::SelectedTracks => "Selected tracks separately",
        }
    }
}

pub enum PreparedExport {
    File(PathBuf, PreparedAudio),
    Tracks(TrackExport),
}

impl PreparedExport {
    pub fn peak(&self) -> f32 {
        match self {
            Self::File(_, audio) => audio.peak,
            Self::Tracks(tracks) => tracks.peak,
        }
    }

    fn persist(self) -> Result<PathBuf> {
        match self {
            Self::File(path, audio) => {
                audio.persist(&path)?;
                Ok(path)
            }
            Self::Tracks(tracks) => Ok(tracks.persist()),
        }
    }
}

impl Studio {
    pub(crate) fn start_export(&mut self, dialogs: &dyn DialogService) {
        if self.pending.is_some() || self.export_warning.is_some() {
            return;
        }
        let range = if self.export_selected_range {
            let Some((start, stop)) = self.range else {
                self.set_status("Select a timeline range to export");
                return;
            };
            start..stop
        } else {
            0..self.session.end()
        };
        if range.is_empty() || self.session.end() == 0 {
            self.set_status("The export range contains no project audio");
            return;
        }
        let scope = self.export_scope;
        let format = self.export_format;
        let encoder = match ExportEncoder::new(format) {
            Ok(encoder) => encoder,
            Err(error) => {
                self.set_status(error.to_string());
                return;
            }
        };
        let mut session = self.session.clone();
        let destination = if scope == ExportScope::Mix {
            let Some(path) = dialogs.pick_audio_export(format) else {
                return;
            };
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case(format.extension()))
            {
                self.set_status(format!(
                    "Choose a filename ending in .{}",
                    format.extension()
                ));
                return;
            }
            let project_path = self.path.as_ref().is_some_and(|project| {
                project == &path
                    || path
                        .canonicalize()
                        .is_ok_and(|dest| project.canonicalize().is_ok_and(|source| source == dest))
            });
            if self.is_audio_path(&path) || project_path {
                self.set_status("Choose a destination outside the project source files");
                return;
            }
            path
        } else {
            if scope == ExportScope::SelectedTracks {
                session
                    .tracks
                    .retain(|track| self.export_tracks.contains(&track.id));
            }
            if session.tracks.is_empty() {
                self.set_status("Choose at least one track in Settings → Export");
                return;
            }
            let Some(folder) = dialogs.pick_track_export_folder() else {
                return;
            };
            folder
        };
        let options = self.wav_options;
        let audio = self.audio.clone();
        let crossfade = self.preferences.auto_crossfade;
        let auto_level = self.export_auto_level;
        self.controlled_job(
            &format!("Rendering {}…", format.label()),
            move |progress| {
                if scope == ExportScope::Mix {
                    let mix = Mix::new_with_crossfade(&session, &audio, crossfade);
                    let file = encoder.prepare(
                        &destination,
                        &mix,
                        range,
                        options,
                        auto_level,
                        |done| progress.report_fraction(done),
                    )?;
                    return Ok(Job::ExportReady(PreparedExport::File(destination, file)));
                }

                // The folder owns all files until the job succeeds and any clipping
                // warning is accepted. Dropping it removes an incomplete batch.
                let mut batch = TrackExport::new(&destination)?;
                let tracks = std::mem::take(&mut session.tracks);
                let total = tracks.len() as f32;
                for (index, mut track) in tracks.into_iter().enumerate() {
                    progress.check()?;
                    let path = batch
                        .path()
                        .join(track_filename(index, &track, format.extension()));
                    // Explicit track choice overrides monitoring mute and solo.
                    track.mute = false;
                    track.solo = false;
                    session.tracks.push(track);
                    let mix = Mix::new_with_crossfade(&session, &audio, crossfade);
                    session.tracks.clear();
                    let file = encoder.prepare(
                        &path,
                        &mix,
                        range.clone(),
                        options,
                        auto_level,
                        |done| progress.report_fraction((index as f32 + done) / total),
                    )?;
                    batch.add_track(&path, file)?;
                }
                progress.check()?;
                Ok(Job::ExportReady(PreparedExport::Tracks(batch)))
            },
        );
    }

    pub fn finish_export(&mut self, confirm: bool) {
        let Some(export) = self.export_warning.take() else {
            return;
        };
        if !confirm {
            self.set_status("Export cancelled");
            return;
        }
        match export.persist() {
            Ok(path) => {
                self.set_status(format!("Exported {}", display_name(&path)));
                self.events.push(AppEvent::Exported(path));
            }
            Err(error) => self.set_status(format!("Could not export audio: {error}")),
        }
    }
}

fn track_filename(index: usize, track: &Track, extension: &str) -> String {
    let name: String = track
        .name
        .trim()
        .chars()
        .take(40)
        .map(|character| {
            if character.is_control() || "<>:\"/\\|?*".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    format!(
        "{:03} - {}.{extension}",
        index + 1,
        name.trim_end_matches([' ', '.'])
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::Path, sync::Arc, time::Duration};
    use waverust_core::{Action, Audio, Clip, Preferences};
    use waverust_storage::{decode, export::ExportFormat};

    struct ExportDialogs<'a>(&'a Path);

    impl DialogService for ExportDialogs<'_> {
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

        fn pick_audio_export(&self, format: ExportFormat) -> Option<PathBuf> {
            Some(self.0.join("Mix").with_extension(format.extension()))
        }

        fn pick_track_export_folder(&self) -> Option<PathBuf> {
            Some(self.0.to_owned())
        }
    }

    fn studio_with_tracks() -> Result<Studio> {
        let mut studio = Studio::with_preferences(Preferences::default());
        let source = PathBuf::from("synthetic.wav");
        studio.audio.insert(
            source.clone(),
            Arc::new(Audio::new(vec![[0.4, -0.2]; 4800])),
        );
        for (index, start) in [480, 960, 1920].into_iter().enumerate() {
            let track = studio.session.add_track("Test/Track".into());
            studio
                .session
                .insert_clip(track, Clip::new(source.clone(), start, 0, 4800))
                .ok_or("Could not insert test clip")?;
            studio.session.tracks[index].mute = index == 1;
            studio.session.tracks[index].solo = index == 2;
        }
        Ok(studio)
    }

    fn export(studio: &mut Studio, dialogs: &ExportDialogs<'_>) -> PathBuf {
        studio.drain_events();
        studio.run(Action::Export, dialogs);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while studio.pending.is_some() && std::time::Instant::now() < deadline {
            studio.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        studio
            .drain_events()
            .into_iter()
            .find_map(|event| match event {
                AppEvent::Exported(path) => Some(path),
                _ => None,
            })
            .unwrap_or_else(|| panic!("Export did not finish: {}", studio.status))
    }

    #[test]
    fn exports_all_or_checked_tracks_with_shared_timing() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let dialogs = ExportDialogs(folder.path());
        let mut studio = studio_with_tracks()?;
        studio.export_auto_level = false;
        studio.export_scope = ExportScope::AllTracks;
        let output = export(&mut studio, &dialogs);
        assert_eq!(std::fs::read_dir(&output)?.count(), 3);
        assert!(output.join("003 - Test_Track.wav").is_file());

        studio.export_scope = ExportScope::SelectedTracks;
        studio.export_tracks.insert(studio.session.tracks[0].id);
        studio.export_tracks.insert(studio.session.tracks[1].id);
        studio.range = Some((240, 6240));
        studio.export_selected_range = true;
        let selected = export(&mut studio, &dialogs);
        assert_ne!(selected, output);
        assert_eq!(std::fs::read_dir(&selected)?.count(), 2);

        for (index, start) in [480, 960].into_iter().enumerate() {
            let all = decode(
                &output.join(format!("00{} - Test_Track.wav", index + 1)),
                10_000,
            )?;
            let sliced = decode(
                &selected.join(format!("00{} - Test_Track.wav", index + 1)),
                10_000,
            )?;
            assert_eq!(all.len(), 6720);
            assert_eq!(sliced.len(), 6000);
            assert_eq!(all.read_range(start - 1..start)?[0], [0.0, 0.0]);
            assert_eq!(all.read_range(240..6240)?, sliced.read_range(0..6000)?);
            assert!((all.read_range(start..start + 1)?[0][0] - 0.4).abs() < 0.001);
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires FFmpeg with libmp3lame on PATH"]
    fn exports_a_decodable_mp3_through_the_file_command() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let mut studio = studio_with_tracks()?;
        studio.export_format = ExportFormat::Mp3;
        let path = export(&mut studio, &ExportDialogs(folder.path()));
        let bytes = std::fs::read(&path)?;
        assert!(bytes.starts_with(b"ID3"));
        let audio = decode(&path, 12_000)?;
        assert!(audio.len() >= studio.session.end());
        let frame = audio.read_range(4000..4001)?[0];
        assert!((0.08..0.35).contains(&frame[0]), "{frame:?}");
        Ok(())
    }
}
