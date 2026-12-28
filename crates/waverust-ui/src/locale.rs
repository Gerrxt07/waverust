use eframe::egui::{Context, Id, Ui};
use std::borrow::Cow;
use waverust_core::Language;

pub fn set(ctx: &Context, language: Language) {
    ctx.data_mut(|data| data.insert_temp(Id::new("editor_language"), language));
}

pub fn language(ctx: &Context) -> Language {
    ctx.data(|data| data.get_temp(Id::new("editor_language")))
        .unwrap_or_default()
}

pub fn text<'a>(ui: &Ui, english: &'a str) -> &'a str {
    translate(language(ui.ctx()), english)
}

pub fn translate(language: Language, english: &str) -> &str {
    if language == Language::English {
        return english;
    }
    match english {
        "File" => "Datei",
        "Edit" => "Bearbeiten",
        "Select" => "Auswählen",
        "View" => "Ansicht",
        "Tracks" => "Spuren",
        "Tools" => "Werkzeuge",
        "Analyze" => "Analyse",
        "Move" => "Verschieben",
        "Play" => "Wiedergabe",
        "Pause" => "Pause",
        "Stop / Return to start" => "Stopp / Zum Anfang",
        "Unsaved changes" => "Ungespeicherte Änderungen",
        "Untitled project" => "Unbenanntes Projekt",
        "Direct Download…" => "Direkt-Download…",
        "Link to an audio file or media page" => "Link zu einer Audiodatei oder Medienseite",
        "Only download audio you have permission to download." => {
            "Lade nur Audio herunter, für das du die Erlaubnis hast."
        }
        "Download to new track" => "Als neue Spur herunterladen",
        "Bar, beat, sixteenth and tick" => "Takt, Schlag, Sechzehntel und Tick",
        "Project tempo · click to enter an exact BPM" => {
            "Projekttempo · klicken, um BPM einzugeben"
        }
        "Enable snapping" => "Einrasten aktivieren",
        "Snap to grid" => "Am Raster einrasten",
        "Snap to clip edges" => "An Clip-Kanten einrasten",
        "On" => "An",
        "Off" => "Aus",
        "Bars" => "Takte",
        "Beats" => "Schläge",
        "Master dynamics" => "Master-Dynamik",
        "Cancel" => "Abbrechen",
        "Cursor" => "Abspielkopf",
        "Click to seek. Drag to select a time range on the active track." => {
            "Klicken zum Springen. Ziehen wählt einen Zeitbereich auf der aktiven Spur."
        }
        "Select all clips on this track · Shift-click to add or remove a track · Drag the header to reorder" => {
            "Alle Clips dieser Spur auswählen · Umschalt-Klick erweitert die Auswahl · Spurkopf zum Sortieren ziehen"
        }
        "Track name" => "Spurname",
        "Track" => "Spur",
        "Mute" => "Stumm",
        "Muted" => "Stumm",
        "Solo excluded" => "Durch Solo stumm",
        "Remove track" => "Spur entfernen",
        "Gain" => "Pegel",
        "Track gain" => "Spurpegel",
        "Track and clip color" => "Spur- und Clip-Farbe",
        "Waveform color" => "Wellenformfarbe",
        "Track / Wave" => "Spur / Welle",
        "Open track and clip effects" => "Spur- und Clip-Effekte öffnen",
        "Expand stem tracks" => "Stem-Spuren ausklappen",
        "Collapse stem tracks" => "Stem-Spuren einklappen",
        "Pan" => "Pan",
        "Stereo balance · left / center / right" => "Stereobalance · links / Mitte / rechts",
        "Center" => "Mitte",
        "1 clip" => "1 Clip",
        "clips" => "Clips",
        "Drag the clip header to move · Drag the waveform to select time · Shift-click to group" => {
            "Clip-Kopf zum Verschieben ziehen · Wellenform für Zeitauswahl ziehen · Umschalt-Klick gruppiert"
        }
        "Drag to move · Drag a fade handle to adjust · Shift-click to group · Alt-drag for free placement" => {
            "Ziehen zum Verschieben · Fade-Griff zum Anpassen ziehen · Umschalt-Klick gruppiert · Alt erlaubt freies Ziehen"
        }
        "Release to create a track" => "Loslassen, um eine Spur anzulegen",
        "Drop audio here to get started" => "Audio hier ablegen",
        "Drop audio or a clip here" => "Audio oder Clip hier ablegen",
        "+ Add track" => "+ Spur hinzufügen",
        "Add a new audio track" => "Neue Audiospur hinzufügen",
        "Effects" => "Effekte",
        "This track has no clips." => "Diese Spur hat keine Clips.",
        "Timeline selection" => "Auswahl in der Timeline",
        "Fade in" => "Einblenden",
        "Fade out" => "Ausblenden",
        "Insert silent clip" => "Stummen Clip einfügen",
        "Generated silence" => "Erzeugte Stille",
        "Clip gain" => "Clip-Pegel",
        "Reverse" => "Rückwärts",
        "Silence" => "Stummschalten",
        "Logarithmic fades" => "Logarithmische Überblendungen",
        "Capture noise from selection" => "Rauschprofil aus Auswahl erfassen",
        "Use captured noise profile" => "Erfasstes Rauschprofil verwenden",
        "Noise reduction" => "Rauschminderung",
        "Noise spectrum" => "Rauschspektrum",
        "Crossfade" => "Überblenden",
        "Shift-select two overlapping clips to crossfade across tracks. With one clip selected, use the previous overlap on its track." => {
            "Zwei überlappende Clips per Umschalt auswählen, um zwischen Spuren zu überblenden. Bei einem Clip gilt die vorige Überlappung auf derselben Spur."
        }
        "Stretch and pitch" => "Länge und Tonhöhe",
        " % length" => " % Länge",
        " semitones" => " Halbtöne",
        "Render to new WAV…" => "Als neue WAV rendern…",
        "Save rendered clip" => "Gerenderten Clip speichern",
        "Rendered clip.wav" => "Gerenderter Clip.wav",
        "WAV audio" => "WAV-Audio",
        "Selected range on this track" => "Ausgewählter Bereich auf dieser Spur",
        "Entire clip" => "Ganzer Clip",
        "Normalize peak" => "Spitzenpegel normalisieren",
        "Apply gain change" => "Pegeländerung anwenden",
        "Silence range" => "Bereich stummschalten",
        "Silence clip" => "Clip stummschalten",
        "3-band EQ" => "3-Band-EQ",
        "Dynamics" => "Dynamik",
        "Low" => "Tiefen",
        "Mid" => "Mitten",
        "High" => "Höhen",
        "Compressor" => "Kompressor",
        "Threshold" => "Schwelle",
        "Ratio" => "Verhältnis",
        "Ceiling" => "Obergrenze",
        "Rename clip…" => "Clip umbenennen…",
        "Clip name" => "Clip-Name",
        "Rename" => "Umbenennen",
        "Source spectrogram" => "Quell-Spektrogramm",
        "−90 to 0 dBFS · source audio" => "−90 bis 0 dBFS · Quellaudio",
        "Export clipping" => "Übersteuerung beim Export",
        "Export anyway" => "Trotzdem exportieren",
        "Ready" => "Bereit",
        "Reading audio…" => "Audio wird gelesen…",
        "Reading sample…" => "Sample wird gelesen…",
        "Opening project…" => "Projekt wird geöffnet…",
        "Downloading audio…" => "Audio wird heruntergeladen…",
        "Separating stems…" => "Stems werden getrennt…",
        "Rendering merged clips…" => "Clips werden zusammengeführt…",
        "Rendering clip…" => "Clip wird gerendert…",
        "Preparing export…" => "Export wird vorbereitet…",
        "Copying project audio…" => "Projektaudio wird kopiert…",
        "Audio imported" => "Audio importiert",
        "Audio cut" => "Audio ausgeschnitten",
        "Audio copied" => "Audio kopiert",
        "Clip split" => "Clip geteilt",
        "Clips merged" => "Clips verbunden",
        "Clip moved" => "Clip verschoben",
        "New project" => "Neues Projekt",
        "Project opened" => "Projekt geöffnet",
        "Project opened with replacement audio" => "Projekt mit Ersatzaudio geöffnet",
        "Operation cancelled" => "Vorgang abgebrochen",
        "Export cancelled" => "Export abgebrochen",
        "Source spectrogram ready" => "Quell-Spektrogramm bereit",
        "Rendered clip ready" => "Gerenderter Clip bereit",
        "Crossfade added" => "Überblendung hinzugefügt",
        "Sample added to the builder." => "Sample zum Baukasten hinzugefügt.",
        "Sample pattern inserted as editable clips." => {
            "Sample-Pattern als bearbeitbare Clips eingefügt."
        }
        "Choose at least one sample step and fit the pattern inside the timeline." => {
            "Setze mindestens einen Sample-Schritt und platziere das Pattern innerhalb der Timeline."
        }
        "Added four stem tracks. The source clip is muted." => {
            "Vier Stem-Spuren hinzugefügt. Der Quellclip ist stumm."
        }
        "No recovery snapshot found" => "Keine Wiederherstellungskopie gefunden",
        "Recovered project. Use Save to choose a project file." => {
            "Projekt wiederhergestellt. Wähle mit Speichern eine Projektdatei."
        }
        "Enter a valid HTTP or HTTPS link." => "Gib einen gültigen HTTP- oder HTTPS-Link ein.",
        "Save your project before downloading audio." => "Speichere dein Projekt vor dem Download.",
        "Save your project before separating stems." => {
            "Speichere dein Projekt vor der Stem-Trennung."
        }
        "Select an audible clip to separate into stems." => {
            "Wähle einen hörbaren Clip für die Stem-Trennung."
        }
        "The four stems would exceed the project's source audio limit." => {
            "Die vier Stems würden das Quellaudio-Limit des Projekts überschreiten."
        }
        "Stem separation needs the local Demucs runtime. See the WaveRust setup instructions." => {
            "Die Stem-Trennung braucht eine lokale Demucs-Laufzeit. Siehe WaveRust-Einrichtungsanleitung."
        }
        "Stem separation supports clips up to 20 minutes. Split a longer clip first." => {
            "Die Stem-Trennung unterstützt Clips bis 20 Minuten. Teile längere Clips zuerst."
        }
        "Select at least two clips on one track to merge." => {
            "Wähle mindestens zwei Clips auf einer Spur zum Verbinden."
        }
        "Select every clip that overlaps the merge range." => {
            "Wähle alle Clips aus, die den Bereich überlappen."
        }
        "Select a clip or time range to analyze" => "Wähle einen Clip oder Zeitbereich zur Analyse",
        "Selected range does not overlap this clip" => {
            "Der gewählte Bereich überlappt den Clip nicht"
        }
        "This clip has no source audio to analyze" => {
            "Dieser Clip enthält kein Quellaudio zur Analyse"
        }
        "Tempo unclear. Editing is ready. Set BPM manually to align the beat grid." => {
            "Tempo unklar. Du kannst direkt bearbeiten und die BPM für das Taktraster von Hand setzen."
        }
        "Select a timeline range to export" => "Wähle einen Zeitbereich für den Export",
        "The export range contains no project audio" => {
            "Der Exportbereich enthält kein Projektaudio"
        }
        "Choose at least one track in Settings → Export" => {
            "Wähle unter Einstellungen → Export mindestens eine Spur"
        }
        "Export is waiting for clipping confirmation" => {
            "Export wartet auf die Bestätigung der Übersteuerung"
        }
        "Selection" => "Auswahl",
        "clips selected" => "Clips ausgewählt",
        "Clip start" => "Clip-Start",
        "Limiter" => "Limiter",
        "Release to cancel import" => "Loslassen, um den Import abzubrechen",
        "Insert at" => "Einfügen bei",
        "Drag and drop is disabled in Settings" => {
            "Ziehen und Ablegen ist in den Einstellungen deaktiviert"
        }
        "Import cancelled" => "Import abgebrochen",
        "Finish the current task before dropping audio" => {
            "Beende den laufenden Vorgang, bevor du Audio ablegst"
        }
        "Drop audio on a track or below the tracks" => "Lege Audio auf oder unter einer Spur ab",
        "Select at least 22 ms of noise within the source clip." => {
            "Wähle mindestens 22 ms Rauschen im Quellclip."
        }
        "The source clip was removed during separation." => {
            "Der Quellclip wurde während der Trennung entfernt."
        }
        "Could not match the separated stems to the source clip." => {
            "Die Stems konnten dem Quellclip nicht zugeordnet werden."
        }
        "Choose a destination outside the project source files" => {
            "Wähle ein Ziel außerhalb der Quelldateien des Projekts"
        }
        "Project backup path conflicts with a source audio file" => {
            "Der Sicherungspfad kollidiert mit einer Audioquelldatei"
        }
        "Choose a new project destination for the portable copy" => {
            "Wähle ein neues Projektziel für die portable Kopie"
        }
        "Select a range that contains audio on the current track." => {
            "Wähle einen Bereich mit Audio auf der aktiven Spur."
        }
        "Length and pitch are unchanged" => "Länge und Tonhöhe sind unverändert",
        _ => english,
    }
}

pub fn status(language: Language, english: &str) -> Cow<'_, str> {
    if language == Language::German {
        for (prefix, german) in [
            ("Estimated tempo ", "Geschätztes Tempo "),
            ("Saved portable copy ", "Portable Kopie gespeichert "),
            ("Saved ", "Gespeichert "),
            ("Exported ", "Exportiert "),
            ("Clip start ", "Clip-Start "),
            ("Selection ", "Auswahl "),
            (
                "Could not save project: ",
                "Projekt konnte nicht gespeichert werden: ",
            ),
            (
                "Could not save settings: ",
                "Einstellungen konnten nicht gespeichert werden: ",
            ),
            ("Could not export: ", "Export fehlgeschlagen: "),
            ("Download failed: ", "Download fehlgeschlagen: "),
            ("Demucs failed: ", "Stem-Trennung fehlgeschlagen: "),
        ] {
            if let Some(detail) = english.strip_prefix(prefix) {
                return Cow::Owned(format!("{german}{detail}"));
            }
        }
    }
    Cow::Borrowed(translate(language, english))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{theme::Palette, toolbar};
    use waverust_app::Studio;
    use waverust_core::Preferences;

    #[test]
    fn editor_menu_and_transport_switch_languages_together() {
        let ctx = Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        for (locale, menu, tool, ready) in [
            (Language::English, "File", "Move", "Ready"),
            (Language::German, "Datei", "Verschieben", "Bereit"),
        ] {
            studio.preferences.language = locale;
            set(&ctx, locale);
            let palette = Palette::new(&studio.preferences);
            let frame = ctx.run(egui_input(), |ctx| {
                toolbar::command_bars(&mut studio, None, ctx, &palette, &mut None);
                toolbar::status_bar(&studio, ctx, &palette);
            });
            for expected in [menu, tool, ready] {
                assert!(frame.shapes.iter().any(|item| matches!(
                    &item.shape, eframe::egui::Shape::Text(text) if text.galley.text() == expected
                )), "{expected}");
            }
        }
    }

    fn egui_input() -> eframe::egui::RawInput {
        use eframe::egui::{Pos2, RawInput, Rect, vec2};
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 750.0))),
            ..RawInput::default()
        }
    }
}
