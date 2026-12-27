use std::path::PathBuf;
use waverust_app::DialogService;
use waverust_storage as storage;

#[derive(Default)]
pub struct RfdDialogs;

impl DialogService for RfdDialogs {
    fn confirm_discard(&self) -> bool {
        rfd::MessageDialog::new()
            .set_title("Unsaved project")
            .set_description("Discard unsaved changes?")
            .set_buttons(rfd::MessageButtons::OkCancel)
            .show()
            == rfd::MessageDialogResult::Ok
    }

    fn pick_audio_files(&self) -> Option<Vec<PathBuf>> {
        rfd::FileDialog::new()
            .add_filter("Audio", storage::EXTENSIONS)
            .pick_files()
    }

    fn pick_audio_file(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Audio", storage::EXTENSIONS)
            .pick_file()
    }

    fn pick_project_open(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("WaveRust project", &["wave", "bak"])
            .pick_file()
    }

    fn pick_audio_folder(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title("Choose folder containing replacement project audio")
            .pick_folder()
    }

    fn pick_project_save(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_file_name("Untitled.wave")
            .add_filter("WaveRust project", &["wave"])
            .save_file()
    }

    fn pick_audio_export(&self, format: storage::export::ExportFormat) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_file_name(format!("Mix.{}", format.extension()))
            .add_filter(format.label(), &[format.extension()])
            .save_file()
    }

    fn pick_track_export_folder(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title("Choose a destination for separate tracks")
            .pick_folder()
    }
}
