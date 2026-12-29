use eframe::egui;
use waverust_app::Studio;
use waverust_core::{TrackId, model::VstEffect};

#[derive(Clone, Default)]
struct Draft {
    original: Vec<VstEffect>,
    effects: Vec<VstEffect>,
}

pub fn panel(ui: &mut egui::Ui, studio: &mut Studio, track: TrackId) {
    let lang = studio.preferences.language;
    ui.separator();
    ui.heading(lang.text("VST3 effects", "VST3-Effekte"));
    let Some(current) = studio
        .session
        .track(track)
        .map(|track| track.plugins.clone())
    else {
        return;
    };
    let id = ui.id().with(("vst_draft", track));
    let mut draft = ui
        .data_mut(|data| data.remove_temp::<Draft>(id))
        .filter(|draft| draft.original == current)
        .unwrap_or(Draft {
            original: current.clone(),
            effects: current,
        });
    ui.label(lang.text("Plugins run in isolated helpers. Parameters and initial state are saved with the project.", "Plugins laufen in eigenen Hilfsprozessen. Parameter und Ausgangszustand werden im Projekt gespeichert."));
    if ui
        .add_enabled(
            draft.effects.len() < 8 && studio.pending.is_none(),
            egui::Button::new(lang.text("Add VST3 file…", "VST3-Datei hinzufügen…")),
        )
        .clicked()
        && let Some(path) = rfd::FileDialog::new()
            .add_filter("VST3", &["vst3"])
            .pick_file()
    {
        studio.add_vst(track, path);
    }
    if ui
        .add_enabled(
            draft.effects.len() < 8 && studio.pending.is_none(),
            egui::Button::new(lang.text("Choose VST3 bundle…", "VST3-Bundle wählen…")),
        )
        .clicked()
        && let Some(path) = rfd::FileDialog::new().pick_folder()
    {
        studio.add_vst(track, path);
    }
    let mut remove = None;
    let mut move_up = None;
    for (index, effect) in draft.effects.iter_mut().enumerate() {
        ui.push_id(index, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut effect.bypass, lang.text("Bypass", "Umgehen"));
                ui.label(&effect.name);
                if ui.small_button("↑").clicked() && index > 0 {
                    move_up = Some(index);
                }
                if ui.small_button("×").clicked() {
                    remove = Some(index);
                }
            });
            ui.collapsing(lang.text("Parameters", "Parameter"), |ui| {
                for parameter in &mut effect.parameters {
                    ui.add(
                        egui::Slider::new(&mut parameter.value, 0.0..=1.0).text(&parameter.name),
                    );
                }
            });
        });
    }
    if let Some(index) = remove {
        draft.effects.remove(index);
    }
    if let Some(index) = move_up {
        draft.effects.swap(index, index - 1);
    }
    if ui
        .add_enabled(
            draft.effects != draft.original,
            egui::Button::new(lang.text("Apply effect chain", "Effektkette anwenden")),
        )
        .clicked()
    {
        studio.edit_vst_chain(track, draft.effects.clone());
        draft.original = draft.effects.clone();
    }
    ui.data_mut(|data| data.insert_temp(id, draft));
}
