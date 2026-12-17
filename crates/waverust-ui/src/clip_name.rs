use eframe::egui;
use waverust_app::Studio;
use waverust_core::ClipId;

#[derive(Clone, Default)]
struct Draft {
    text: String,
    frame: u64,
}

pub fn menu(ui: &mut egui::Ui, studio: &mut Studio, id: ClipId) {
    ui.add_enabled_ui(studio.pending.is_none(), |ui| {
        ui.menu_button("Rename clip…", |ui| {
            let Some(clip) = studio.clip(id) else { return };
            let draft_id = ui.id().with(id);
            let frame = ui.ctx().cumulative_frame_nr();
            let previous = ui.data_mut(|data| data.remove_temp::<Draft>(draft_id));
            let (mut text, fresh) = match previous {
                Some(draft) if frame.saturating_sub(draft.frame) <= 1 => (draft.text, false),
                _ => (clip.display_name(), true),
            };
            let input = ui.add(egui::TextEdit::singleline(&mut text).hint_text("Clip name"));
            if fresh {
                input.request_focus();
            }
            let enter =
                input.lost_focus() && ui.input(|events| events.key_pressed(egui::Key::Enter));
            if ui.button("Rename").clicked() || enter {
                studio.rename_clip(id, &text);
                ui.close();
            } else {
                ui.data_mut(|data| data.insert_temp(draft_id, Draft { text, frame }));
            }
        });
    });
}
