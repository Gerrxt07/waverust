use std::path::PathBuf;
use waverust_app::DialogService;
use waverust_storage as storage;

#[derive(Default)]
pub struct RfdDialogs(pub waverust_core::Language);

impl DialogService for RfdDialogs {
    fn confirm_discard(&self) -> bool {
        rfd::MessageDialog::new()
            .set_title(self.0.text("Unsaved project", "Ungespeichertes Projekt"))
            .set_description(self.0.text(
                "Discard unsaved changes?",
                "Ungespeicherte Änderungen verwerfen?",
            ))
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
            .add_filter(
                self.0.text("WaveRust project", "WaveRust-Projekt"),
                &["wave", "bak"],
            )
            .pick_file()
    }

    fn pick_audio_folder(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title(self.0.text(
                "Choose folder containing replacement project audio",
                "Ordner mit Ersatzaudio für das Projekt wählen",
            ))
            .pick_folder()
    }

    fn pick_project_save(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_file_name(self.0.text("Untitled.wave", "Unbenannt.wave"))
            .add_filter(
                self.0.text("WaveRust project", "WaveRust-Projekt"),
                &["wave"],
            )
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
            .set_title(self.0.text(
                "Choose a destination for separate tracks",
                "Zielordner für einzelne Spuren wählen",
            ))
            .pick_folder()
    }
}
