use crate::{
    theme::{CONTROL_H, Palette},
    widgets::{accent_button, button, field_rect},
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, Sense, Stroke, StrokeKind,
    Ui, UiBuilder, pos2, vec2,
};
use waverust_app::Studio;
use waverust_core::{Action, display_name};

const ROW_H: f32 = 20.0;

pub fn library_panel(studio: &mut Studio, ui: &mut Ui, command: &mut Option<Action>) {
    let palette = Palette::new(&studio.preferences);
    let area = ui.max_rect();
    let p = ui.painter().clone();
    p.line_segment(
        [
            pos2(area.max.x - 0.5, area.min.y),
            pos2(area.max.x - 0.5, area.max.y),
        ],
        Stroke::new(1.0_f32, palette.hairline),
    );

    // Tab strip, 28 high, with the accent underline on the active tab.
    let tabs = Rect::from_min_size(area.min, vec2(area.width(), 28.0));
    p.text(
        pos2(tabs.min.x + 12.0, tabs.center().y),
        Align2::LEFT_CENTER,
        "Samples",
        FontId::proportional(12.5),
        palette.text,
    );
    p.text(
        pos2(tabs.max.x - 12.0, tabs.center().y),
        Align2::RIGHT_CENTER,
        studio.samples.len().to_string(),
        FontId::monospace(11.0),
        palette.muted,
    );
    p.line_segment(
        [
            pos2(tabs.min.x + 10.0, tabs.max.y - 1.5),
            pos2(tabs.min.x + 70.0, tabs.max.y - 1.5),
        ],
        Stroke::new(2.0_f32, palette.accent),
    );
    p.line_segment(
        [pos2(area.min.x, tabs.max.y), pos2(area.max.x, tabs.max.y)],
        Stroke::new(1.0_f32, palette.hairline),
    );

    // Filter field (26 high) with a small filter glyph.
    let filter = Rect::from_min_max(
        pos2(area.min.x + 8.0, tabs.max.y + 6.0),
        pos2(area.max.x - 10.0, tabs.max.y + 6.0 + CONTROL_H),
    );
    field_rect(ui, &palette, filter, "Filter samples", &mut studio.search);
    p.text(
        pos2(filter.min.x + 10.0, filter.center().y),
        Align2::CENTER_CENTER,
        "⌕",
        FontId::proportional(14.0),
        palette.muted,
    );

    // Locations bar: label plus Choose folder button.
    let mut top = filter.max.y + 6.0;
    let locations = Rect::from_min_max(
        pos2(area.min.x + 8.0, top),
        pos2(area.max.x - 10.0, top + 22.0),
    );
    p.text(
        locations.left_center(),
        Align2::LEFT_CENTER,
        "Locations",
        FontId::proportional(10.5),
        palette.muted,
    );
    let choose = Rect::from_min_size(
        pos2(locations.max.x - 84.0, locations.min.y + 1.0),
        vec2(84.0, 20.0),
    );
    let choose_resp = ui
        .interact(choose, ui.id().with("choose_folder"), Sense::click())
        .on_hover_text("Choose a local sample folder");
    p.rect_filled(
        choose,
        CornerRadius::same(4),
        if choose_resp.hovered() {
            palette.elevated
        } else {
            palette.button
        },
    );
    p.text(
        choose.center(),
        Align2::CENTER_CENTER,
        "Choose folder…",
        FontId::proportional(11.0),
        palette.text,
    );
    if choose_resp.clicked() {
        *command = Some(Action::Library);
    }
    if let Some(folder) = &studio.preferences.folder {
        let folder_r = Rect::from_min_max(locations.min, pos2(choose.min.x - 6.0, locations.max.y));
        p.with_clip_rect(folder_r).text(
            pos2(locations.left() + 62.0, locations.center().y),
            Align2::LEFT_CENTER,
            display_name(folder),
            FontId::proportional(10.5),
            palette.muted,
        );
    }
    top = locations.max.y + 6.0;

    // Footer with preview and insert actions.
    let footer = Rect::from_min_max(pos2(area.min.x, area.max.y - 66.0), area.max);
    p.line_segment(
        [footer.left_top(), footer.right_top()],
        Stroke::new(1.0_f32, palette.hairline),
    );
    let list = Rect::from_min_max(pos2(area.min.x, top), pos2(area.max.x - 4.0, footer.min.y));

    let filter_text = studio.search.to_lowercase();
    let visible: Vec<_> = studio
        .samples
        .iter()
        .filter(|path| display_name(path).to_lowercase().contains(&filter_text))
        .cloned()
        .collect();

    if studio.samples.is_empty() {
        let card = Rect::from_min_max(
            pos2(area.min.x + 10.0, top + 4.0),
            pos2(area.max.x - 10.0, top + 66.0),
        );
        p.rect_filled(card, CornerRadius::same(8), palette.panel);
        p.rect_stroke(
            card,
            CornerRadius::same(8),
            Stroke::new(1.0_f32, palette.hairline),
            StrokeKind::Inside,
        );
        p.text(
            pos2(card.left() + 12.0, card.top() + 16.0),
            Align2::LEFT_TOP,
            "Choose a local folder with kicks, loops",
            FontId::proportional(12.0),
            palette.muted,
        );
        p.text(
            pos2(card.left() + 12.0, card.top() + 34.0),
            Align2::LEFT_TOP,
            "or other audio to build your library.",
            FontId::proportional(12.0),
            palette.muted,
        );
    } else if visible.is_empty() {
        p.text(
            pos2(area.min.x + 12.0, top + 10.0),
            Align2::LEFT_TOP,
            "No matches",
            FontId::proportional(12.0),
            palette.muted,
        );
    } else {
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(list)
                .layout(Layout::top_down(Align::Min)),
        );
        let width = list.width();
        let mut chosen: Option<std::path::PathBuf> = None;
        let mut insert = false;
        egui::ScrollArea::vertical()
            .scroll_source(
                egui::scroll_area::ScrollSource::SCROLL_BAR
                    | egui::scroll_area::ScrollSource::MOUSE_WHEEL,
            )
            .auto_shrink([false, false])
            .show_rows(&mut child, ROW_H, visible.len(), |ui, range| {
                for path in &visible[range] {
                    let (row, response) =
                        ui.allocate_exact_size(vec2(width, ROW_H), Sense::click());
                    let selected = studio.sample.as_ref() == Some(path);
                    if selected {
                        ui.painter()
                            .rect_filled(row, 0.0, palette.accent.gamma_multiply(0.28));
                    } else if response.hovered() {
                        ui.painter().rect_filled(row, 0.0, palette.button);
                    }
                    let label = display_name(path);
                    ui.painter().text(
                        pos2(row.left() + 8.0, row.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(12.0),
                        palette.text,
                    );
                    let response = response.on_hover_text(path.display().to_string());
                    if response.clicked() {
                        chosen = Some(path.clone());
                    }
                    if response.double_clicked() {
                        chosen = Some(path.clone());
                        insert = true;
                    }
                }
            });
        if let Some(path) = chosen {
            studio.sample = Some(path);
        }
        if insert {
            *command = Some(Action::Insert);
        }
    }

    let footer_ui_rect = Rect::from_min_max(
        pos2(footer.min.x + 8.0, footer.min.y + 10.0),
        pos2(footer.max.x - 10.0, footer.max.y - 8.0),
    );
    let mut foot = ui.new_child(
        UiBuilder::new()
            .max_rect(footer_ui_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    let selected_name = studio
        .sample
        .as_deref()
        .map_or_else(|| "No sample selected".to_string(), display_name);
    foot.add(
        egui::Label::new(
            egui::RichText::new(selected_name)
                .size(11.5)
                .color(palette.muted),
        )
        .truncate(),
    );
    foot.add_space(4.0);
    foot.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if button(ui, &palette, "Preview").clicked() && studio.sample.is_some() {
            *command = Some(Action::Preview);
        }
        let insert_label = "Insert at playhead";
        if studio.sample.is_some() {
            if accent_button(ui, &palette, insert_label).clicked() {
                *command = Some(Action::Insert);
            }
        } else {
            ui.add_enabled(
                false,
                egui::Button::new(egui::RichText::new(insert_label).size(12.0))
                    .min_size(vec2(0.0, CONTROL_H)),
            );
        }
    });
    let _ = (Color32::TRANSPARENT, palette);
}
