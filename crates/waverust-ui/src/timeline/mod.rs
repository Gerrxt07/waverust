use crate::locale::text as tr;
use waverust_core::history::Gesture;
mod drag_preview;
pub mod grid;
mod stem_rows;
pub mod waveform;

use crate::{
    file_drop::FileDrop,
    theme::{Palette, RULER_H, TRACK_HEADER_W, TRACK_ROW_H, animate, color},
    timeline::{
        grid::{TimelineAxis, paint_lane_grid, paint_timeline_grid, time},
        waveform::{CLIP_HEADER_HEIGHT, ClipAppearance, fade_handles, paint_clip},
    },
    widgets::{control_feedback, fader, mini_badge},
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};
use waverust_app::{ClipDrag, FadeSide, ImportTarget, Studio, editing::TrackEdit};
use waverust_core::{Action, ClipId, MAX_FRAMES, SAMPLE_RATE};

const HEADER: f32 = TRACK_HEADER_W;
const ROW: f32 = TRACK_ROW_H;
const RULER: f32 = RULER_H;
const ADD_BTN_H: f32 = 26.0;

fn fade_zone(shown: Rect, handles: [egui::Pos2; 2], pos: egui::Pos2) -> Option<FadeSide> {
    let body_top = shown.top() + CLIP_HEADER_HEIGHT.min(shown.height());
    if shown.height() <= CLIP_HEADER_HEIGHT + 6.0 || pos.y < body_top {
        return None;
    }
    handles
        .into_iter()
        .zip([FadeSide::In, FadeSide::Out])
        .filter(|(point, _)| {
            shown.contains(*point)
                && (point.x - pos.x).abs() <= 7.0
                && (point.y - pos.y).abs() <= 7.0
        })
        .min_by(|(a, _), (b, _)| a.distance_sq(pos).total_cmp(&b.distance_sq(pos)))
        .map(|(_, side)| side)
}

pub fn arrangement(
    studio: &mut Studio,
    ui: &mut Ui,
    command: &mut Option<Action>,
    file_drop: Option<FileDrop>,
) {
    let palette = Palette::new(&studio.preferences);
    let fx_track = crate::effects::active_track(ui.ctx());
    let prefs_anim = studio.preferences.animations;
    let prefs_reorder = studio.preferences.track_reorder;
    let prefs_drag_drop = studio.preferences.drag_drop;
    let full = ui.max_rect();
    let timeline_width = (full.width() - HEADER).max(1.0);
    studio.timeline_width = timeline_width;
    let x = full.left() + HEADER;

    // Wheel zoom and Shift-wheel pan.
    let pointer = ui.input(|input| input.pointer.hover_pos());
    let mut pan = 0.0;
    if ui.rect_contains_pointer(full)
        && let Some(pointer) = pointer
    {
        let (factor, horizontal) = ui.input_mut(|input| {
            (
                input.zoom_delta(),
                std::mem::take(&mut input.smooth_scroll_delta.x),
            )
        });
        if factor != 1.0 || horizontal != 0.0 {
            studio.follow_playhead = false;
            studio.zoom_timeline(factor, Some(pointer.x - full.left() - HEADER));
            pan = horizontal;
        }
    }
    let scale = studio.zoom / SAMPLE_RATE as f32;
    let visible = (timeline_width / scale) as usize;
    let was_visible =
        studio.cursor >= studio.view_start && studio.cursor <= studio.view_start + visible;
    if studio.playing
        && studio.preferences.follow_playhead_on_play
        && studio.follow_playhead
        && !was_visible
    {
        studio.view_start = studio.cursor.saturating_sub(visible / 10);
    }
    let max_start = studio
        .session
        .end()
        .max(studio.cursor)
        .max(visible)
        .max(studio.view_start)
        .min(MAX_FRAMES.saturating_sub(visible));
    let max_start = if studio.drag.is_some() {
        max_start
            .max(studio.view_start.saturating_add(visible / 2))
            .min(MAX_FRAMES.saturating_sub(visible))
    } else {
        max_start
    };
    studio.view_start = (studio.view_start as f64 - f64::from(pan / scale))
        .round()
        .clamp(0.0, max_start as f64) as usize;
    if (studio.drag.is_some() || studio.fade_drag.is_some())
        && let Some(p) = ui.input(|i| i.pointer.interact_pos())
    {
        let left = full.left() + HEADER;
        let right = full.right();
        let amount = (visible / 55).max(1);
        if p.x >= right - 28.0 && p.x <= right {
            studio.view_start = (studio.view_start + amount).min(max_start);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        } else if p.x <= left + 28.0 && p.x >= left {
            studio.view_start = studio.view_start.saturating_sub(amount);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    let axis = TimelineAxis {
        left: x,
        start: studio.view_start,
        scale: f64::from(studio.zoom) / f64::from(SAMPLE_RATE),
    };
    let frame_for_x = |px: f32| axis.frame(px).round() as usize;
    let x_for_frame = |frame: usize| axis.x(frame as f64);

    let ruler = Rect::from_min_max(pos2(x, full.top()), pos2(full.right(), full.top() + RULER));
    let corner = Rect::from_min_max(full.min, pos2(x, full.top() + RULER));
    let tracks_view = Rect::from_min_max(pos2(full.left(), full.top() + RULER), full.max);

    // Fixed chrome: canvas, header corner and ruler.
    let root_painter = ui.painter().clone();
    root_painter.rect_filled(full, 0, palette.canvas);
    root_painter.rect_filled(corner, 0, palette.chrome);
    root_painter.rect_filled(ruler, 0, palette.chrome);
    root_painter.line_segment(
        [corner.left_bottom(), corner.right_bottom()],
        Stroke::new(1.0_f32, palette.hairline),
    );
    root_painter.line_segment(
        [pos2(x - 0.5, full.top()), pos2(x - 0.5, full.bottom())],
        Stroke::new(1.0_f32, palette.hairline),
    );
    root_painter.text(
        pos2(corner.left() + 12.0, corner.center().y),
        Align2::LEFT_CENTER,
        tr(ui, "Tracks"),
        FontId::proportional(11.5),
        palette.muted,
    );
    root_painter.text(
        pos2(corner.right() - 8.0, corner.center().y),
        Align2::RIGHT_CENTER,
        studio.session.tracks.len().to_string(),
        FontId::monospace(10.5),
        palette.muted,
    );
    paint_timeline_grid(
        &root_painter.with_clip_rect(ruler),
        axis,
        ruler,
        ruler.bottom(),
        &studio.session,
        &palette,
    );
    let ruler_painter = root_painter.with_clip_rect(ruler);
    let cursor_x_root = x_for_frame(studio.cursor);
    if (x..=full.right()).contains(&cursor_x_root) {
        let cursor_color = palette.playhead;
        ruler_painter.line_segment(
            [
                pos2(cursor_x_root, ruler.top() + 8.0),
                pos2(cursor_x_root, ruler.bottom()),
            ],
            Stroke::new(1.5_f32, cursor_color),
        );
        ruler_painter.add(egui::Shape::convex_polygon(
            vec![
                pos2(cursor_x_root - 5.0, ruler.top() + 2.0),
                pos2(cursor_x_root + 5.0, ruler.top() + 2.0),
                pos2(cursor_x_root + 5.0, ruler.top() + 7.0),
                pos2(cursor_x_root, ruler.top() + 12.0),
                pos2(cursor_x_root - 5.0, ruler.top() + 7.0),
            ],
            cursor_color,
            Stroke::NONE,
        ));
    }

    // Ruler interactions happen outside the scrolling track area so the ruler stays fixed.
    let ruler_response = ui
        .interact(ruler, ui.id().with("ruler"), Sense::click_and_drag())
        .on_hover_text(tr(
            ui,
            "Click to seek. Drag to select a time range on the active track.",
        ));
    let mut drag_range = None;
    let mut finish_range = false;
    let mut seek = None;
    let pending = studio.pending.is_some();
    if ruler_response.drag_started()
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
    {
        studio.range_start = Some(frame_for_x(press.x));
    }
    if ruler_response.dragged() || ruler_response.drag_stopped() {
        drag_range = studio.range_start.zip(
            ui.input(|i| i.pointer.interact_pos())
                .map(|p| frame_for_x(p.x)),
        );
    }
    if ruler_response.clicked() {
        seek = ruler_response
            .interact_pointer_pos()
            .map(|p| frame_for_x(p.x));
    }
    finish_range |= ruler_response.drag_stopped();

    // The track list cancels only a drop that ends there, not a drag passing over it.
    let drop_enabled = prefs_drag_drop;
    let cancel_zone = Rect::from_min_max(full.min, pos2(x - 0.5, full.bottom()));
    let drop_position = file_drop.as_ref().and_then(|drop| drop.position);
    let cancel_drop_here = drop_enabled
        && studio.preferences.cancel_drop_on_track_list
        && drop_position.is_some_and(|position| cancel_zone.contains(position));
    let drop_hover = drop_position.filter(|_| drop_enabled && !cancel_drop_here);

    let expanded_key = egui::Id::new("expanded_stem_tracks");
    let mut expanded = ui
        .data(|data| {
            data.get_temp::<std::collections::BTreeSet<waverust_core::TrackId>>(expanded_key)
        })
        .unwrap_or_default();
    let track_rows = stem_rows::StemRows::new(
        &studio.session,
        studio.preferences.single_track_stems,
        &expanded,
    );
    let count = track_rows.rows.len();
    let mut import_target = None;
    let mut remove_track = None;
    let mut selected: Option<(usize, Option<ClipId>, Option<usize>)> = None;
    let mut edit = None;
    let mut clip_press = None;
    let mut drag_range_lane = false;
    let mut range_row = None;
    let extend = ui.input(|i| i.modifiers.shift);
    let alt = ui.input(|i| i.modifiers.alt);
    let released = ui.input(|i| i.pointer.any_released());
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let solo_active = studio.session.solo_active();

    let mut content_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(tracks_view)
            .layout(Layout::top_down(Align::Min)),
    );
    content_ui.set_clip_rect(tracks_view.intersect(ui.clip_rect()));

    egui::ScrollArea::vertical()
        .scroll_source(
            egui::scroll_area::ScrollSource::SCROLL_BAR
                | egui::scroll_area::ScrollSource::MOUSE_WHEEL,
        )
        .auto_shrink([false, false])
        .show(&mut content_ui, |ui| {
            let content_height = (ROW * (count + 1) as f32).max(tracks_view.height());
            let (_, alloc) = ui.allocate_space(vec2(full.width(), content_height));
            let rect = Rect::from_min_size(
                pos2(full.left(), alloc.top()),
                vec2(full.width(), content_height),
            );
            let rows_top = rect.top();
            let rows_bottom = rows_top + ROW * count as f32;
            let new_track_top = rows_bottom;
            let lanes = Rect::from_min_max(pos2(x, rows_top), pos2(full.right(), rows_bottom));
            let new_track_lane = Rect::from_min_size(pos2(x, new_track_top), vec2(timeline_width, ROW));
            let new_track_area = Rect::from_min_size(pos2(full.left(), new_track_top), vec2(full.width(), ROW));
            let painter = ui.painter().clone();

            // Lane grounds first, then the beat grid, then rows, headers and clips.
            let clip_bounds = painter.clip_rect();
            let first_visible = ((clip_bounds.top() - rows_top) / ROW).floor() as usize;
            let end_visible = (((clip_bounds.bottom() - rows_top) / ROW).ceil() as usize).min(count);
            let visible = first_visible..end_visible;
            for position in visible.clone() {
                let row = track_rows.rows[position];
                let y = rows_top + position as f32 * ROW;
                let lane = Rect::from_min_size(pos2(x, y), vec2(timeline_width, ROW));
                let track = &studio.session.tracks[row];
                let audible = track.is_audible(solo_active);
                let ground = if audible {
                    palette.lane(row)
                } else {
                    palette
                        .lane(row)
                        .lerp_to_gamma(palette.inactive_track(), 0.16)
                };
                let selection = animate(
                    ui.ctx(),
                    ui.id().with(("track_lane_active", track.id)),
                    studio.is_track_selected(track.id),
                    prefs_anim,
                );
                painter.rect_filled(
                    lane,
                    0,
                    ground.lerp_to_gamma(palette.accent, 0.10 * selection),
                );
                painter.line_segment(
                    [lane.left_bottom(), lane.right_bottom()],
                    Stroke::new(1.0_f32, palette.hairline),
                );
            }
            if studio.preferences.show_beat_grid && rows_bottom > rows_top {
                let grid_clip = Rect::from_min_max(pos2(x, rows_top), pos2(full.right(), rows_bottom))
                    .intersect(ui.clip_rect());
                paint_lane_grid(
                    &painter.with_clip_rect(grid_clip),
                    axis,
                    Rect::from_min_max(pos2(x, rows_top), pos2(full.right(), rows_bottom)),
                    rows_top,
                    rows_bottom,
                    &studio.session,
                    &palette,
                );
            }

            for position in visible {
                let row = track_rows.rows[position];
                let y = rows_top + position as f32 * ROW;
                let lane = Rect::from_min_size(pos2(x, y), vec2(timeline_width, ROW));
                let header = Rect::from_min_size(pos2(full.left(), y), vec2(HEADER, ROW));
                if !ui.is_rect_visible(header.union(lane)) {
                    continue;
                }
                let track = studio.session.tracks[row].clone();
                let track_id = track.id;
                let audible = track.is_audible(solo_active);
                let tint = if audible {
                    color(track.color)
                } else {
                    palette.inactive_track()
                };
                let is_active_track = studio.track == Some(track_id);
                let active_amount = animate(
                    ui.ctx(),
                    ui.id().with(("track_active", track_id)),
                    is_active_track,
                    prefs_anim,
                );
                let header_selected = studio.is_track_selected(track_id);
                let clip_count = track.clips.len();

                let base_header = if row % 2 == 1 {
                    palette.chrome.lerp_to_gamma(palette.canvas, 0.16)
                } else {
                    palette.chrome
                };
                let header_fill = if !audible {
                    base_header.lerp_to_gamma(palette.inactive_track(), 0.15)
                } else {
                    base_header.lerp_to_gamma(tint, 0.18 * active_amount)
                };
                painter.rect_filled(header, 0, header_fill);
                painter.rect_filled(
                    Rect::from_min_size(header.min, vec2(5.0, ROW)),
                    0,
                    if audible { tint } else { palette.inactive_track() },
                );
                painter.line_segment(
                    [header.left_bottom(), header.right_bottom()],
                    Stroke::new(1.0_f32, palette.hairline),
                );
                painter.line_segment(
                    [header.right_top(), header.right_bottom()],
                    Stroke::new(1.0_f32, palette.hairline),
                );

                // The whole header background is a drag grip for reordering tracks.
                let header_response = ui.interact(
                    header,
                    ui.id().with(("track_header", track_id)),
                    Sense::click_and_drag(),
                );
                let can_reorder = prefs_reorder && track_rows.parent(row).is_none();
                if can_reorder && !pending && header_response.drag_started() {
                    studio.track_drag = Some(track_id);
                }
                if can_reorder && header_response.hovered() && studio.track_drag.is_none() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }

                let mut name_buf = track.name.clone();
                let mut gain = track.gain;
                let mut pan = track.pan;
                let mut mute = track.mute;
                let mut solo = track.solo;
                let mut track_color = track.color;
                let mut waveform_color = track.waveform;
                let mut changed = false;

                // Row number (doubles as "select all clips on this track").
                let indent = if track_rows.parent(row).is_some() { 8.0 } else { 0.0 };
                let number_rect = Rect::from_min_size(
                    pos2(header.left() + 12.0 + indent, header.top() + 5.0),
                    vec2(24.0, 16.0),
                );
                let number_response = ui.interact(
                    number_rect,
                    ui.id().with(("track_num", track_id)),
                    Sense::click(),
                );
                let num_fill = if header_selected {
                    tint.gamma_multiply(0.32)
                } else if number_response.hovered() {
                    palette.button
                } else {
                    palette.recessed
                };
                painter.rect_filled(number_rect, CornerRadius::same(3), num_fill);
                painter.rect_stroke(
                    number_rect,
                    CornerRadius::same(3),
                    Stroke::new(
                        1.0_f32,
                        if header_selected {
                            tint
                        } else {
                            palette.hairline
                        },
                    ),
                    StrokeKind::Inside,
                );
                painter.text(
                    number_rect.center(),
                    Align2::CENTER_CENTER,
                    format!("{:02}", position + 1),
                    FontId::monospace(10.5),
                    if header_selected {
                        palette.text
                    } else {
                        palette.muted
                    },
                );
                let number_response = number_response.on_hover_text(
                    tr(ui, "Select all clips on this track · Shift-click to add or remove a track · Drag the header to reorder"),
                );
                if number_response.clicked() && !pending {
                    selected = Some((row, None, None));
                }

                // Track name field.
                let name_rect = Rect::from_min_max(
                    pos2(header.left() + 40.0 + indent, header.top() + 4.0),
                    pos2(header.right() - 28.0, header.top() + 24.0),
                );
                let mut name_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt(("track_name", track_id))
                        .max_rect(name_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                name_ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                {
                    let visuals = name_ui.visuals_mut();
                    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
                    visuals.widgets.hovered.weak_bg_fill = palette.button;
                    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
                    visuals.widgets.active.weak_bg_fill = palette.recessed;
                    visuals.widgets.active.bg_stroke = Stroke::NONE;
                }
                name_ui.add_enabled_ui(!pending, |ui| {
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut name_buf)
                                .frame(false)
                                .margin(Margin::symmetric(2, 1))
                                .font(FontId::proportional(12.0))
                                .desired_width(name_rect.width() - 4.0),
                        )
                        .on_hover_text(tr(ui, "Track name"))
                        .changed();
                });

                // M / S toggles and remove button.
                let mute_rect = Rect::from_min_size(
                    pos2(header.left() + 12.0, header.top() + 29.0),
                    vec2(19.0, 16.0),
                );
                let solo_rect = Rect::from_min_size(
                    pos2(header.left() + 36.0, header.top() + 29.0),
                    vec2(19.0, 16.0),
                );
                let remove_rect = Rect::from_min_size(
                    pos2(header.right() - 23.0, header.top() + 5.0),
                    vec2(16.0, 16.0),
                );
                let mut mute_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt(("mute", track_id))
                        .max_rect(mute_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                if mini_badge(&mut mute_ui, &palette, "M", mute, palette.mute, tr(ui, "Mute")).clicked()
                    && !pending
                {
                    mute = !mute;
                    changed = true;
                }
                let mut solo_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt(("solo", track_id))
                        .max_rect(solo_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                if mini_badge(&mut solo_ui, &palette, "S", solo, palette.solo, "Solo").clicked()
                    && !pending
                {
                    solo = !solo;
                    changed = true;
                }
                let remove_response = ui
                    .interact(
                        remove_rect,
                        ui.id().with(("track_remove", track_id)),
                        Sense::click(),
                    )
                    .on_hover_text(tr(ui, "Remove track"));
                if remove_response.hovered() && !pending {
                    painter.rect_filled(
                        remove_rect,
                        CornerRadius::same(3),
                        palette.mute,
                    );
                }
                painter.text(
                    remove_rect.center(),
                    Align2::CENTER_CENTER,
                    "×",
                    FontId::proportional(13.0),
                    if remove_response.hovered() && !pending {
                        palette.on_color(palette.mute)
                    } else {
                        palette.muted
                    },
                );
                if remove_response.clicked() && !pending {
                    remove_track = Some(row);
                }

                // Track status.
                if let Some(&stems) = track_rows.counts.get(&row) {
                    let open = expanded.contains(&track_id);
                    let mut group_ui = ui.new_child(UiBuilder::new()
                        .id_salt(("stem_expand", track_id))
                        .max_rect(Rect::from_min_size(pos2(header.left() + 61.0, header.top() + 27.0), vec2(81.0, 20.0)))
                        .layout(Layout::left_to_right(Align::Center)));
                    group_ui.spacing_mut().interact_size.y = 20.0;
                    group_ui.spacing_mut().button_padding = vec2(4.0, 1.0);
                    let label = format!("{} {stems} Stems", if open { "▾" } else { "▸" });
                    if group_ui.button(label).on_hover_text(tr(ui, if open { "Collapse stem tracks" } else { "Expand stem tracks" })).clicked() {
                        if open {
                            expanded.remove(&track_id);
                            if track_rows.parent(studio.active_track_index()) == Some(row) {
                                selected = Some((row, None, None));
                            }
                        } else {
                            expanded.insert(track_id);
                        }
                    }
                }
                let tag = if mute {
                    tr(ui, "Muted").to_string()
                } else if !audible {
                    tr(ui, "Solo excluded").to_string()
                } else if clip_count == 1 {
                    tr(ui, "1 clip").to_string()
                } else {
                    format!("{clip_count} {}", tr(ui, "clips"))
                };
                if !track_rows.counts.contains_key(&row) {
                painter.text(
                    pos2(header.left() + 62.0, header.top() + 37.0),
                    Align2::LEFT_CENTER,
                    tag,
                    FontId::proportional(10.5),
                    palette.muted,
                );
                }
                let color_row_height = 18.0;
                let color_row_top = header.top() + 102.0;
                let gain_rect = Rect::from_min_size(
                    pos2(header.left() + 12.0, header.top() + 52.0),
                    vec2(HEADER - 24.0, 20.0),
                );
                let mut gain_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt(("gain", track_id))
                        .max_rect(gain_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                let mut gain_db = if gain == 0.0 { -20.0 } else { 20.0 * gain.log10() };
                gain_ui.add_sized(vec2(32.0, 20.0), egui::Label::new(RichText::new(tr(ui, "Gain")).size(10.5).color(palette.muted)));
                let gain_response = fader(
                    &mut gain_ui, !pending,
                    egui::Slider::new(&mut gain_db, -20.0..=20.0)
                        .step_by(1.0)
                        .clamping(egui::SliderClamping::Edits)
                        .show_value(false),
                );
                let mut gesture = None;
                if gain_response.changed() {
                    gesture = (gain_response.dragged() || gain_response.drag_stopped()).then_some(Gesture::TrackGain(track_id));
                    gain = 10.0_f32.powf(gain_db / 20.0);
                    changed = true;
                }
                let gain_text = if gain == 0.0 {
                    "−∞ dB".to_owned()
                } else {
                    format!("{:+.0} dB", 20.0 * gain.log10())
                };
                gain_response.on_hover_text(format!("{}: {gain_text}", tr(ui, "Track gain")));
                gain_ui.label(RichText::new(gain_text).monospace().size(10.5));

                // Track and waveform color pickers.
                let color_rect = Rect::from_min_size(
                    pos2(header.left() + 12.0, color_row_top),
                    vec2(HEADER - 24.0, color_row_height),
                );
                let mut color_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt(("track_colors", track_id))
                        .max_rect(color_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                color_ui.spacing_mut().interact_size.y = color_row_height;
                color_ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
                changed |= color_ui
                    .add_enabled_ui(!pending, |ui| {
                        let a = ui
                            .color_edit_button_srgb(&mut track_color)
                            .on_hover_text(tr(ui, "Track and clip color"))
                            .changed();
                        let b = ui
                            .color_edit_button_srgb(&mut waveform_color)
                            .on_hover_text(tr(ui, "Waveform color"))
                            .changed();
                        ui.label(
                            RichText::new(tr(ui, "Track / Wave"))
                                .color(palette.muted)
                                .size(10.0),
                        );
                        a || b
                    })
                    .inner;
                let effects_rect = Rect::from_min_size(
                    pos2(header.right() - 87.0, header.top() + 27.0), vec2(75.0, 20.0),
                );
                let mut effects_ui = ui.new_child(
                    UiBuilder::new().id_salt(("track_effects", track_id))
                        .max_rect(effects_rect).layout(Layout::left_to_right(Align::Center)),
                );
                let fx_color = if track.effects.active() { palette.accent } else { palette.text };
                let fx_label = if track.effects.active() { format!("FX • {}", tr(ui, "On")) } else { "FX".to_owned() };
                let fx_button = egui::Button::new(RichText::new(fx_label).strong().color(fx_color))
                    .min_size(effects_rect.size())
                    .selected(fx_track == Some(track_id));
                let fx = effects_ui.add_enabled(!pending, fx_button)
                    .on_hover_text(tr(ui, "Open track and clip effects"));
                control_feedback(&effects_ui, &fx, palette.accent);
                if fx.clicked() {
                    crate::effects::toggle(ui.ctx(), track_id);
                }
                let mut pan_ui = ui.new_child(
                    UiBuilder::new().id_salt(("pan", track_id))
                        .max_rect(Rect::from_min_size(pos2(header.left() + 12.0, header.top() + 76.0), vec2(HEADER - 24.0, 20.0)))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                pan_ui.add_sized(vec2(32.0, 20.0), egui::Label::new(RichText::new(tr(ui, "Pan")).size(10.5).color(palette.muted)));
                let pan_response = fader(&mut pan_ui, !pending, egui::Slider::new(&mut pan, -1.0..=1.0).step_by(0.01).show_value(false))
                    .on_hover_text(tr(ui, "Stereo balance · left / center / right"));
                if pan_response.changed() {
                    changed = true;
                    gesture = (pan_response.dragged() || pan_response.drag_stopped()).then_some(Gesture::TrackPan(track_id));
                }
                let pan_text = if pan == 0.0 { tr(ui, "Center").to_owned() } else {
                    format!("{} {:02.0}%", if pan < 0.0 { "L" } else { "R" }, pan.abs() * 100.0)
                };
                pan_ui.label(RichText::new(pan_text).monospace().size(10.5));
                if changed && !pending {
                    edit = Some((
                        row,
                        TrackEdit {
                            name: name_buf,
                            gain,
                            pan,
                            mute,
                            solo,
                            color: track_color,
                            waveform: waveform_color,
                        },
                        gesture,
                    ));
                }

                // Lane interactions.
                let lane_response = ui.interact(
                    lane,
                    ui.id().with(("lane", track_id)),
                    if studio.range_tool {
                        Sense::click_and_drag()
                    } else {
                        Sense::click()
                    },
                );
                if lane_response.clicked()
                    && let Some(p) = lane_response.interact_pointer_pos()
                {
                    let frame = frame_for_x(p.x);
                    let clip = studio.clip_at(row, frame);
                    selected = Some((row, clip, Some(frame)));
                }
                if studio.range_tool {
                    if lane_response.drag_started()
                        && let Some(press) = ui.input(|i| i.pointer.press_origin())
                    {
                        studio.range_start = Some(frame_for_x(press.x));
                        range_row = Some(row);
                    }
                    if lane_response.dragged() || lane_response.drag_stopped() {
                        range_row = Some(row);
                        drag_range = studio.range_start.zip(
                            ui.input(|i| i.pointer.interact_pos())
                                .map(|p| frame_for_x(p.x)),
                        );
                        drag_range_lane = true;
                        finish_range |= lane_response.drag_stopped();
                    }
                }

                for (clip_index, clip) in track.clips.iter().enumerate() {
                    let bounds = Rect::from_min_max(
                        pos2(x_for_frame(clip.start), y + 4.0),
                        pos2(
                            x_for_frame(clip.end()).max(x_for_frame(clip.start) + 4.0),
                            y + ROW - 4.0,
                        ),
                    );
                    let shown = bounds.intersect(lane);
                    if !shown.is_positive() {
                        continue;
                    }
                    let active =
                        studio.selected == Some(clip.id) || studio.group.contains(&clip.id);
                    let selection = animate(
                        ui.ctx(),
                        ui.id().with(("clip_sel", clip.id)),
                        active,
                        prefs_anim,
                    );
                    let (fade_in, fade_out) =
                        track.effective_fades(clip_index, studio.preferences.auto_crossfade);
                    let mut clip_painter = painter.clone();
                    if studio.drag.is_some() && active {
                        clip_painter.multiply_opacity(0.52);
                    }
                    paint_clip(
                        &clip_painter,
                        shown,
                        axis,
                        &studio.audio,
                        &palette,
                        ClipAppearance {
                            track: &track,
                            clip,
                            start: clip.start,
                            selected: active,
                            selection,
                            audible,
                            moving: false,
                            fade_in,
                            fade_out,
                        },
                    );

                    for position in &clip.transients {
                        let x = x_for_frame(clip.start + position);
                        if shown.x_range().contains(x) { clip_painter.line_segment([pos2(x,shown.top()+CLIP_HEADER_HEIGHT),pos2(x,shown.bottom())],Stroke::new(1.0_f32,palette.accent)); }
                    }
                    if let Some(source) = &clip.stretch {
                        for marker in source.warp.iter().skip(1).take(source.warp.len().saturating_sub(2)) {
                            let target = if clip.effects.reversed { clip.length - marker.target } else { marker.target };
                            let x = x_for_frame(clip.start+target);
                            if shown.x_range().contains(x) { clip_painter.line_segment([pos2(x,shown.top()),pos2(x,shown.bottom())],Stroke::new(2.0_f32,palette.accent)); }
                        }
                    }
                    let header_bottom = (shown.top() + CLIP_HEADER_HEIGHT).min(shown.bottom());
                    let hitbox = if studio.range_tool {
                        Rect::from_min_max(shown.min, pos2(shown.right(), header_bottom))
                    } else {
                        shown
                    };
                    let handles = fade_handles(header_bottom, axis, clip.start, clip.length, fade_in, fade_out);
                    let response = ui.interact(hitbox, ui.id().with(("clip", clip.id)), Sense::click_and_drag());
                    let response = response.on_hover_text(tr(ui, if studio.range_tool {
                        "Drag the clip header to move · Drag the waveform to select time · Shift-click to group"
                    } else {
                        "Drag to move · Drag a fade handle to adjust · Shift-click to group · Alt-drag for free placement"
                    }));
                    response.context_menu(|ui| {
                        crate::clip_name::menu(ui, studio, clip.id);
                        let label = crate::settings::action_label(Action::SeparateStems, studio.preferences.language);
                        if ui.add_enabled(studio.can_separate_stems(clip.id), egui::Button::new(label)).clicked() {
                            studio.separate_stems(clip.id);
                            ui.close();
                        }
                    });
                    control_feedback(ui, &response, palette.accent);
                    let hover_handle = (!studio.range_tool).then(|| response.hover_pos()).flatten().and_then(|hover| fade_zone(shown, handles, hover));
                    for (handle, side) in handles.into_iter().zip([FadeSide::In, FadeSide::Out]) {
                        let amount = animate(
                            ui.ctx(),
                            response.id.with(("fade_highlight", side == FadeSide::Out)),
                            response.hovered() && hover_handle == Some(side)
                                || studio.fade_drag.is_some_and(|(id, active, _)| id == clip.id && active == side),
                            prefs_anim,
                        );
                        if amount > 0.0 && shown.contains(handle) {
                            painter.with_clip_rect(shown).circle_stroke(
                                handle, 4.0 + amount * 2.0,
                                Stroke::new(1.0_f32, palette.accent.gamma_multiply(amount)),
                            );
                        }
                    }
                    if response.hovered() {
                        if hover_handle.is_some() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        } else if prefs_drag_drop {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        }
                    }
                    if response.clicked()
                        && let Some(p) = response.interact_pointer_pos()
                    {
                        selected = Some((
                            row,
                            Some(clip.id),
                            (!extend).then(|| frame_for_x(p.x)),
                        ));
                    }
                    if response.drag_started()
                        && !pending
                        && studio.fade_drag.is_none()
                        && let Some(press) = ui.input(|i| i.pointer.press_origin())
                    {
                        if !studio.range_tool && let Some(side) = fade_zone(shown, handles, press) {
                            if studio.selected != Some(clip.id)
                                && !studio.group.contains(&clip.id)
                            {
                                studio.pick_clips(row, Some(clip.id), false);
                            }
                            studio.store_undo();
                            let offset = match side {
                                FadeSide::In if fade_in > 0 => (clip.start + fade_in) as isize - frame_for_x(press.x) as isize,
                                FadeSide::Out if fade_out > 0 => (clip.end() - fade_out) as isize - frame_for_x(press.x) as isize,
                                _ => 0,
                            };
                            studio.fade_drag = Some((clip.id, side, offset));
                        } else if prefs_drag_drop {
                            clip_press = Some(ClipDrag {
                                anchor: clip.id,
                                press_frame: frame_for_x(press.x),
                            });
                        }
                    }
                }

                // Automatic crossfade X over overlapping clips on this track.
                if studio.preferences.auto_crossfade && !track.one_shots && track.clips.len() > 1 {
                    let cross_painter = painter.with_clip_rect(lane.intersect(ui.clip_rect()));
                    for i in 0..track.clips.len() {
                        for j in i + 1..track.clips.len() {
                            let a = &track.clips[i];
                            let b = &track.clips[j];
                            let overlap_start = a.start.max(b.start);
                            let overlap_end = a.end().min(b.end());
                            if overlap_start < overlap_end {
                                let left = x_for_frame(overlap_start);
                                let right = x_for_frame(overlap_end);
                                if right > left {
                                    let top = y + 6.0;
                                    let bottom = y + ROW - 6.0;
                                    let line_color = palette.text.gamma_multiply(0.55);
                                    cross_painter.line_segment(
                                        [pos2(left, top), pos2(right, bottom)],
                                        Stroke::new(1.2_f32, line_color),
                                    );
                                    cross_painter.line_segment(
                                        [pos2(left, bottom), pos2(right, top)],
                                        Stroke::new(1.2_f32, line_color),
                                    );
                                }
                            }
                        }
                    }
                }
            }

            // New-track drop target below the last track and its "+ Track" button in the header.
            let clip_new_track = studio
                .drag
                .as_ref()
                .zip(pointer)
                .is_some_and(|(_, p)| new_track_area.contains(p));
            let file_new_track = drop_hover.is_some_and(|p| new_track_area.contains(p));
            let new_hover = clip_new_track || file_new_track;
            let new_amount = animate(
                ui.ctx(),
                ui.id().with("new_track_drop"),
                new_hover,
                prefs_anim,
            );
            let card = Rect::from_min_max(
                pos2(new_track_lane.left() + 4.0, new_track_top + 8.0),
                pos2(new_track_lane.right() - 8.0, new_track_top + 8.0 + ADD_BTN_H),
            );
            if drop_enabled && card.width() > 0.0 {
                painter.rect_filled(
                    card,
                    CornerRadius::same(4),
                    palette
                        .recessed
                        .lerp_to_gamma(palette.accent, 0.18 * new_amount),
                );
                painter.rect_stroke(
                    card,
                    CornerRadius::same(4),
                    Stroke::new(
                        if new_amount > 0.4 { 1.5_f32 } else { 1.0_f32 },
                        palette.hairline.lerp_to_gamma(palette.accent, new_amount),
                    ),
                    StrokeKind::Inside,
                );
                painter.with_clip_rect(card).text(
                    card.center(),
                    Align2::CENTER_CENTER,
                    tr(ui, if new_hover {
                        "Release to create a track"
                    } else if count == 0 {
                        "Drop audio here to get started"
                    } else {
                        "Drop audio or a clip here"
                    }),
                    FontId::proportional(11.5),
                    palette.muted.lerp_to_gamma(palette.text, new_amount),
                );
            }

            let plus_rect = Rect::from_min_size(
                pos2(full.left() + 10.0, new_track_top + 8.0),
                vec2(HEADER - 20.0, ADD_BTN_H),
            );
            let plus_response = ui
                .interact(
                    plus_rect,
                    ui.id().with("add_track_below"),
                    Sense::click(),
                )
                .on_hover_text(tr(ui, "Add a new audio track"));
            let hover_amount = animate(
                ui.ctx(),
                ui.id().with("add_track_hover"),
                plus_response.hovered(),
                prefs_anim,
            );
            painter.rect_filled(
                plus_rect,
                CornerRadius::same(4),
                palette
                    .button
                    .lerp_to_gamma(palette.elevated, hover_amount),
            );
            control_feedback(ui, &plus_response, palette.accent);
            painter.text(
                pos2(plus_rect.left() + 10.0, plus_rect.center().y),
                Align2::LEFT_CENTER,
                tr(ui, "+ Add track"),
                FontId::proportional(12.0),
                palette.text,
            );
            if plus_response.clicked() && !pending {
                *command = Some(Action::AddTrack);
            }

            if let Some(drag) = clip_press {
                if studio.selected != Some(drag.anchor)
                    && !studio.group.contains(&drag.anchor)
                    && let Some((row, _)) = studio.clip_location(drag.anchor)
                {
                    studio.pick_clips(row, Some(drag.anchor), false);
                }
                if let Some((row, _)) = studio.clip_location(drag.anchor)
                    && !expanded.contains(&studio.session.tracks[row].id)
                    && let Some(source) = studio.clip(drag.anchor)
                {
                    let source_name = source.display_name();
                    let children: Vec<_> = track_rows.children(row)
                        .map(|child| &studio.session.tracks[child])
                        .filter(|child| child.stem_source == Some(source.id)
                            || (child.stem_source.is_none()
                                && child.name.starts_with(&format!("{source_name} · "))
                                && child.clips.first().is_some_and(|clip| clip.start == source.start)))
                        .flat_map(|child| child.clips.iter().map(|clip| clip.id))
                        .collect();
                    studio.group.extend(children);
                }
                studio.range = None;
                studio.drag_free = alt;
                studio.drag = Some(drag);
            }
            let free = alt || studio.drag_free;

            // Fade handle dragging updates the clip's fade in/out directly.
            if let Some((id, side, offset)) = studio.fade_drag
                && let Some(p) = pointer
                && primary_down
                && let Some(clip) = studio.clip(id)
            {
                let frame = frame_for_x(p.x).saturating_add_signed(offset);
                let length = match side {
                    FadeSide::In => frame.saturating_sub(clip.start),
                    FadeSide::Out => clip.end().saturating_sub(frame),
                }
                .min(clip.length);
                studio.set_fade(id, side, length);
            }

            let destination = studio
                .drag
                .as_ref()
                .zip(pointer)
                .and_then(|(drag, p)| {
                    let (anchor_row, _) = studio.clip_location(drag.anchor)?;
                    let frames = frame_for_x(p.x) as isize - drag.press_frame as isize;
                    let magnet = (studio.preferences.snap
                        && !free
                        && (studio.preferences.snap_to_beat
                            || studio.preferences.snap_to_clip_edges || studio.preferences.snap_to_transients))
                    .then_some(((8.0 / axis.scale) as usize).max(1));
                    let collapsed_group = track_rows.counts.contains_key(&anchor_row)
                        && !expanded.contains(&studio.session.tracks[anchor_row].id);
                    if collapsed_group {
                        return Some((drag.anchor, studio.plan_clip_move(drag.anchor, 0, frames, magnet, free)));
                    }
                    if new_track_area.contains(p) {
                        Some((
                            drag.anchor,
                            studio.plan_clip_move_new_track(drag.anchor, frames, magnet),
                        ))
                    } else if lanes.contains(p) {
                        let target = ((p.y - lanes.top()) / ROW) as usize;
                        let movement = studio.plan_clip_move(
                            drag.anchor,
                            *track_rows.rows.get(target)? as isize - anchor_row as isize,
                            frames,
                            magnet,
                            free,
                        );
                        Some((drag.anchor, movement))
                    } else {
                        None
                    }
                });

            let lift = animate(ui.ctx(), ui.id().with("drag_lift"), destination.is_some(), prefs_anim);
            let tilt = if prefs_anim && destination.is_some() {
                let velocity = ui.input(|input| input.pointer.velocity());
                let target = (velocity.x / 1350.0 + velocity.y / 3000.0).clamp(-1.0, 1.0) * -0.085;
                if target.abs() >= 0.001 {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
                }
                ui.ctx().animate_value_with_time(ui.id().with("drag_sway"), target, 0.105)
            } else {
                if prefs_anim {
                    ui.ctx().animate_value_with_time(ui.id().with("drag_sway"), 0.0, 0.0);
                }
                0.0
            };
            if let Some((anchor, movement)) = destination {
                let ids = studio.moving_clips();
                let ghost_clip = Rect::from_min_max(
                    pos2(x, rows_top),
                    pos2(full.right(), new_track_top + ROW),
                )
                .intersect(ui.clip_rect());
                let ghost_painter = painter.with_clip_rect(ghost_clip);
                for id in ids.into_iter().filter(|id| *id != anchor).chain(std::iter::once(anchor)) {
                    if let Some((old_row, _)) = studio.clip_location(id)
                        && let Some(clip) = studio.clip(id)
                    {
                        let start = (clip.start as isize + movement.frames) as usize;
                        let row = if movement.new_track {
                            count
                        } else {
                            let target = (old_row as isize + movement.rows) as usize;
                            let Some(position) = track_rows.position(target) else { continue };
                            position
                        };
                        let top = rows_top + row as f32 * ROW;
                        let left = x_for_frame(start);
                        let bounds = Rect::from_min_size(
                            pos2(left, top + 4.0),
                            vec2(
                                (clip.length as f32 * scale).max(4.0),
                                ROW - 8.0,
                            ),
                        );
                        let source_track = &studio.session.tracks[old_row];
                        let is_anchor = id == anchor;
                        let target = bounds.intersect(ghost_clip);
                        if !target.is_positive() {
                            continue;
                        }
                        ghost_painter.rect_stroke(
                            target, 4,
                            Stroke::new(1.0_f32, palette.accent.gamma_multiply(if is_anchor { 0.75 } else { 0.4 })),
                            StrokeKind::Inside,
                        );
                        let elevation = if is_anchor { 9.0 * lift } else { 3.0 * lift };
                        let lifted = bounds.translate(vec2(0.0, -elevation));
                        let shown = lifted.intersect(ghost_clip);
                        if !shown.is_positive() {
                            continue;
                        }
                        // Cap the edge displacement on clips that span much of the viewport.
                        let max_tilt = 20.0 / shown.width().max(1.0);
                        let angle = if is_anchor { tilt.clamp(-max_tilt, max_tilt) } else { 0.0 };
                        drag_preview::paint_tilted(&ghost_painter, shown.center(), angle, || {
                            ghost_painter.rect_filled(
                                shown.translate(vec2(3.0 + lift * 2.0, 4.0 + elevation)),
                                CornerRadius::same(5),
                                Color32::from_black_alpha(if is_anchor { 85 } else { 38 }),
                            );
                            paint_clip(
                                &ghost_painter,
                                shown,
                                axis,
                                &studio.audio,
                                &palette,
                                ClipAppearance {
                                    track: source_track,
                                    clip,
                                    start,
                                    selected: true,
                                    selection: 1.0,
                                    audible: source_track.is_audible(solo_active),
                                    moving: true,
                                    fade_in: clip.fade_in.min(clip.length),
                                    fade_out: clip.fade_out.min(clip.length),
                                },
                            );
                        });
                    }
                }
                if let Some(guide) = movement.guide {
                    let guide_amount = animate(
                        ui.ctx(),
                        ui.id().with("snap_guide"),
                        true,
                        prefs_anim,
                    );
                    let guide_x = x_for_frame(guide);
                    ghost_painter.line_segment(
                        [pos2(guide_x, rows_top), pos2(guide_x, new_track_top + ROW)],
                        Stroke::new(1.5_f32, palette.accent.gamma_multiply(guide_amount)),
                    );
                }
                if let Some(p) = pointer
                    && let Some(clip) = studio.clip(anchor)
                {
                    let start = (clip.start as isize + movement.frames) as usize;
                    let label = time(start);
                    let text_width = label.len() as f32 * 7.4 + 14.0;
                    let pill = Rect::from_min_size(
                        pos2(p.x + 12.0, p.y - 26.0),
                        vec2(text_width, 18.0),
                    );
                    let pill_painter = painter.with_clip_rect(full);
                    pill_painter.rect_filled(pill, CornerRadius::same(4), palette.panel);
                    pill_painter.rect_stroke(
                        pill,
                        CornerRadius::same(4),
                        Stroke::new(1.0_f32, palette.accent),
                        StrokeKind::Inside,
                    );
                    pill_painter.text(
                        pill.center(),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::monospace(11.0),
                        palette.text,
                    );
                }
            }

            // File drop preview and target highlight.
            if let Some(position) = drop_hover
                && ui
                    .ctx()
                    .layer_id_at(position)
                    .is_none_or(|layer| layer == ui.layer_id())
            {
                let frame = frame_for_x(position.x);
                if !pending && frame < MAX_FRAMES {
                    let target_bounds = if position.y < rows_top || position.y >= rows_bottom {
                        import_target = Some(ImportTarget::NewTracks { frame });
                        Some(new_track_lane)
                    } else {
                        let index = ((position.y - rows_top) / ROW) as usize;
                        if let Some(&row) = track_rows.rows.get(index) {
                            import_target = Some(ImportTarget::Track { row, frame });
                            Some(Rect::from_min_size(
                                pos2(x, rows_top + index as f32 * ROW),
                                vec2(timeline_width, ROW),
                            ))
                        } else {
                            import_target = Some(ImportTarget::NewTracks { frame });
                            Some(new_track_lane)
                        }
                    };
                    if let Some(bounds) = target_bounds {
                        let bounds = bounds.intersect(ui.clip_rect());
                        let accent = palette.accent;
                        let target_amount = animate(
                            ui.ctx(),
                            ui.id().with("file_drop_target"),
                            true,
                            prefs_anim,
                        );
                        painter.rect_filled(
                            bounds,
                            CornerRadius::same(4),
                            accent.gamma_multiply(0.14 * target_amount),
                        );
                        painter.rect_stroke(
                            bounds,
                            CornerRadius::same(4),
                            Stroke::new(
                                1.0_f32,
                                accent.gamma_multiply(0.65 * target_amount),
                            ),
                            StrokeKind::Inside,
                        );
                        let guide_x = x_for_frame(frame);
                        painter.line_segment(
                            [
                                pos2(guide_x, rows_top.max(tracks_view.top())),
                                pos2(guide_x, bounds.bottom()),
                            ],
                            Stroke::new(2.0_f32, accent),
                        );
                        let label = format!("{} {}", tr(ui, "Insert at"), time(frame));
                        let pill = Rect::from_min_size(
                            position + vec2(12.0, -24.0),
                            vec2(label.len() as f32 * 7.2 + 14.0, 18.0),
                        );
                        painter.rect_filled(pill, CornerRadius::same(4), palette.panel);
                        painter.rect_stroke(
                            pill,
                            CornerRadius::same(4),
                            Stroke::new(1.0_f32, accent),
                            StrokeKind::Inside,
                        );
                        painter.text(
                            pill.center(),
                            Align2::CENTER_CENTER,
                            label,
                            FontId::monospace(11.0),
                            palette.text,
                        );
                    }
                }
            }

            // Time range overlay. Only the highlight eases, never the selected frame edges.
            let selecting = animate(ui.ctx(), ui.id().with("range_selecting"), drag_range.is_some(), prefs_anim);
            if let Some((a, b)) = drag_range.or(studio.range) {
                let from = a.min(b);
                let to = a.max(b);
                let left = x_for_frame(from);
                let right = x_for_frame(to);
                let shade = palette.accent.gamma_multiply(0.20 + 0.10 * selecting);
                let top = rows_top
                    + track_rows.position_or_parent(range_row.unwrap_or_else(|| studio.active_track_index())).unwrap_or(0) as f32 * ROW;
                let bracket = Rect::from_min_max(
                    pos2(left, ruler.top() + 2.0),
                    pos2(right, ruler.top() + 14.0),
                )
                .intersect(ruler);
                if bracket.is_positive() {
                    root_painter.rect_filled(bracket, CornerRadius::same(3), palette.accent);
                    if bracket.width() >= 68.0 {
                        root_painter
                            .with_clip_rect(bracket.shrink2(vec2(4.0, 0.0)))
                            .text(
                                bracket.center(),
                                Align2::CENTER_CENTER,
                                time(to - from),
                                FontId::monospace(9.5),
                                palette.on_accent(),
                            );
                    }
                }
                let lane_selection = Rect::from_min_max(
                    pos2(left, top),
                    pos2(right, (top + ROW).min(rows_bottom)),
                )
                .intersect(lanes);
                if lane_selection.is_positive() {
                    painter.rect_filled(lane_selection, 0, shade);
                    painter.rect_stroke(
                        lane_selection,
                        0,
                        Stroke::new(1.0_f32, palette.accent),
                        StrokeKind::Inside,
                    );
                }
            }

            // Playhead line across the scrolling rows.
            let playing = animate(ui.ctx(), ui.id().with("playhead_running"), studio.playing, prefs_anim);
            let cursor_x = x_for_frame(studio.cursor);
            if (x..=full.right()).contains(&cursor_x) {
                let bottom = (rows_bottom.max(new_track_top + ROW)).min(rect.bottom());
                if playing > 0.0 {
                    painter.line_segment(
                        [pos2(cursor_x, rows_top), pos2(cursor_x, bottom)],
                        Stroke::new(5.0_f32, palette.playhead.gamma_multiply(0.20 * playing)),
                    );
                }
                painter.line_segment(
                    [pos2(cursor_x, rows_top), pos2(cursor_x, bottom)],
                    Stroke::new(1.5_f32, palette.playhead),
                );
            }

            // Track reorder insertion point and drop.
            if let Some(dragged) = studio.track_drag {
                if let Some(from) = studio.session.track_index(dragged) {
                    if let Some(p) = pointer {
                        let insertion = (((p.y - rows_top) / ROW).round() as isize)
                            .clamp(0, count as isize)
                            as usize;
                        let line_y = rows_top + insertion as f32 * ROW;
                        let line = Rect::from_min_max(
                            pos2(full.left(), line_y - 1.5),
                            pos2(full.right(), line_y + 1.5),
                        );
                        painter.rect_filled(line, 0, palette.accent);
                        painter.rect_filled(
                            Rect::from_center_size(line.center(), vec2(8.0, 8.0)),
                            CornerRadius::same(4),
                            palette.accent,
                        );
                        if released || !primary_down {
                            let boundary = track_rows.rows.get(insertion).copied()
                                .map(|row| track_rows.parent(row).unwrap_or(row))
                                .unwrap_or(studio.session.tracks.len());
                            let to = boundary.saturating_sub(usize::from(boundary > from));
                            if to != from {
                                studio.reorder_track(from, to);
                            }
                            studio.track_drag = None;
                        }
                    } else if released || !primary_down {
                        studio.track_drag = None;
                    }
                } else {
                    studio.track_drag = None;
                }
            }

            if released {
                let fade_released = studio.fade_drag.take().is_some();
                studio.drag = None;
                studio.track_drag = None;
                studio.drag_free = false;
                if let Some((anchor, movement)) = destination {
                    studio.apply_clip_move(anchor, movement);
                }
                if fade_released {
                    studio.update_mix();
                    studio.dirty = true;
                }
            } else if !primary_down {
                studio.drag = None;
                studio.drag_free = false;
                studio.track_drag = None;
                if studio.fade_drag.take().is_some() {
                    studio.update_mix();
                    studio.dirty = true;
                }
            }

            if let Some((row, track_edit, gesture)) = edit {
                studio.edit_track(row, track_edit, gesture, track_rows.children(row));
            }
            if let Some(row) = remove_track {
                studio.remove_track_at(row);
            }
            let _ = drag_range_lane;
        });

    ui.data_mut(|data| data.insert_temp(expanded_key, expanded));

    if let Some((row, clip, at)) = selected {
        if clip.is_none() && at.is_none() {
            if !extend {
                studio.pick_clips(row, None, false);
            }
            studio.pick_clips(row, None, true);
        } else {
            studio.pick_clips(row, clip, extend);
        }
        if let Some(at) = at {
            studio.seek(at);
        }
    }
    if let Some(at) = seek {
        studio.range = None;
        studio.seek(at);
    }
    if let Some(row) = range_row {
        studio.track = studio.session.tracks.get(row).map(|t| t.id);
        studio.selected = None;
        studio.group.clear();
    }
    if finish_range {
        studio.range_start = None;
        if let Some((from, to)) = drag_range {
            studio.select_range(from, to);
        }
    }

    // Cancellation feedback over the far-left track-list area.
    if cancel_drop_here {
        let overlay = cancel_zone;
        root_painter.rect_filled(
            overlay,
            0,
            Color32::from_rgba_unmultiplied(
                palette.mute.r(),
                palette.mute.g(),
                palette.mute.b(),
                if palette.dark { 34 } else { 22 },
            ),
        );
        root_painter.rect_stroke(
            overlay,
            CornerRadius::same(0),
            Stroke::new(1.0_f32, palette.mute),
            StrokeKind::Inside,
        );
        root_painter.text(
            overlay.center(),
            Align2::CENTER_CENTER,
            tr(ui, "Release to cancel import"),
            FontId::proportional(11.5),
            palette.text,
        );
    }

    if let Some(drop) = file_drop.as_ref()
        && !drop.paths.is_empty()
    {
        if !drop_enabled {
            studio.set_status("Drag and drop is disabled in Settings");
        } else if cancel_drop_here {
            studio.set_status("Import cancelled");
        } else if let Some(target) = import_target {
            studio.import(drop.paths.clone(), target);
        } else {
            studio.set_status(if studio.pending.is_some() {
                "Finish the current task before dropping audio"
            } else {
                "Drop audio on a track or below the tracks"
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;
    use std::{path::PathBuf, sync::Arc};
    use waverust_app::{Job, NoopDialogs};
    use waverust_audio::{Mix, Result};
    use waverust_core::{Audio, Clip, Library, Preferences, Session, Track, ZoomAnchor};
    use waverust_storage as storage;

    const ROW0_Y: f32 = RULER + ROW / 2.0;
    const ROW1_Y: f32 = RULER + ROW + ROW / 2.0;

    #[test]
    fn drag_moves_clip_between_lanes_and_snaps_start() {
        let ctx = Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        let audio = PathBuf::from("kick.wav");
        let length = SAMPLE_RATE as usize * 2;
        studio
            .audio
            .insert(audio.clone(), Arc::new(Audio::new(vec![[0.3; 2]; length])));
        let t0 = studio.session.add_track("Kick".into());
        studio.session.add_track("Drums".into());
        studio
            .session
            .insert_clip(t0, Clip::new(audio, 0, 0, length))
            .unwrap();
        drag(&ctx, &mut studio, pos2(280.0, ROW0_Y), pos2(376.0, ROW1_Y));
        assert!(studio.session.tracks[0].clips.is_empty());
        assert_eq!(
            studio.session.tracks[1].clips[0].start,
            SAMPLE_RATE as usize
        );
    }

    #[test]
    fn select_tool_drags_only_clip_headers_and_move_tool_drags_the_body() {
        let ctx = Context::default();
        let (mut studio, ids) = setup_clip_studio(&[(0, 96_000)]);
        studio.preferences.snap = false;
        studio.run(Action::RangeTool, &NoopDialogs);
        let x = HEADER + 50.0;
        drag(&ctx, &mut studio, pos2(x, ROW0_Y), pos2(x + 96.0, ROW0_Y));
        assert_eq!(studio.clip(ids[0]).unwrap().start, 0);
        assert_eq!(studio.range.map(|(from, to)| to - from), Some(48_000));

        let header_y = RULER + 4.0 + CLIP_HEADER_HEIGHT / 2.0;
        drag(
            &ctx,
            &mut studio,
            pos2(x, header_y),
            pos2(x + 96.0, header_y),
        );
        assert_eq!(studio.clip(ids[0]).unwrap().start, 48_000);
        assert_eq!(studio.range, None);

        studio.run(Action::RangeTool, &NoopDialogs);
        drag(
            &ctx,
            &mut studio,
            pos2(HEADER + 100.0, ROW0_Y),
            pos2(HEADER + 196.0, ROW0_Y),
        );
        assert_eq!(studio.clip(ids[0]).unwrap().start, 96_000);
    }

    #[test]
    fn selection_tool_draws_a_range_on_the_target_track() {
        let ctx = Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        studio.session.add_track("One".into());
        let t1 = studio.session.add_track("Two".into());
        studio.range_tool = true;
        drag(&ctx, &mut studio, pos2(280.0, ROW1_Y), pos2(376.0, ROW1_Y));
        assert_eq!(studio.track, Some(t1));
        assert_eq!(studio.active_track_index(), 1);
        let (from, to) = studio.range.unwrap();
        assert_eq!(to - from, SAMPLE_RATE as usize);
    }

    fn drag(ctx: &Context, studio: &mut Studio, start: egui::Pos2, end: egui::Pos2) {
        drag_with_modifiers(ctx, studio, start, end, egui::Modifiers::NONE);
    }

    fn drag_with_modifiers(
        ctx: &Context,
        studio: &mut Studio,
        start: egui::Pos2,
        end: egui::Pos2,
        modifiers: egui::Modifiers,
    ) {
        let mut render = |events, modifiers| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 620.0))),
                    modifiers,
                    events,
                    ..egui::RawInput::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| arrangement(studio, ui, &mut None, None));
                },
            );
        };
        let button = |pos, pressed, modifiers| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        render(Vec::new(), egui::Modifiers::NONE);
        render(
            vec![egui::Event::PointerMoved(start)],
            egui::Modifiers::NONE,
        );
        render(
            vec![button(start, true, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        render(vec![egui::Event::PointerMoved(end)], modifiers);
        // Releasing the modifier before the button must not undo free placement.
        render(
            vec![button(end, false, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        render(Vec::new(), egui::Modifiers::NONE);
    }

    fn setup_clip_studio(clips: &[(usize, usize)]) -> (Studio, Vec<ClipId>) {
        let mut studio = Studio::with_preferences(Preferences::default());
        let path = PathBuf::from("clip.wav");
        let length = SAMPLE_RATE as usize * 2;
        studio
            .audio
            .insert(path.clone(), Arc::new(Audio::new(vec![[0.25; 2]; length])));
        let track = studio.session.add_track("Track".into());
        let ids = clips
            .iter()
            .map(|&(start, len)| {
                studio
                    .session
                    .insert_clip(track, Clip::new(path.clone(), start, 0, len))
                    .unwrap()
            })
            .collect();
        studio.session.ensure_ids();
        (studio, ids)
    }

    #[test]
    fn option_drag_bypasses_snapping_and_overlap_avoidance() {
        let ctx = Context::default();
        let (mut studio, _) = setup_clip_studio(&[(0, 96_000)]);
        let start = pos2(HEADER + 50.0, ROW0_Y);
        let end = pos2(HEADER + 152.0, ROW0_Y);
        drag_with_modifiers(&ctx, &mut studio, start, end, egui::Modifiers::ALT);
        assert_eq!(studio.session.tracks[0].clips[0].start, 51_000);

        studio.session.tracks[0].clips.clear();
        studio.session.insert_clip(
            studio.session.tracks[0].id,
            Clip::new(PathBuf::from("clip.wav"), 0, 0, 15_000),
        );
        studio.session.insert_clip(
            studio.session.tracks[0].id,
            Clip::new(PathBuf::from("clip.wav"), 20_000, 0, 10_000),
        );
        studio.preferences.snap = false;
        studio.preferences.auto_overlap = false;
        // 15 px at 96 px/s is 7 500 frames: a normal drag pushes the clip to 15 000.
        let start = pos2(HEADER + 50.0, ROW0_Y);
        let end = pos2(HEADER + 35.0, ROW0_Y);
        drag(&ctx, &mut studio, start, end);
        assert!(
            studio.session.tracks[0]
                .clips
                .iter()
                .any(|clip| clip.start == 15_000)
        );
        // Drag again with Option/Alt to keep an intentional overlap.
        let (mut free_studio, _) = setup_clip_studio(&[(0, 15_000)]);
        free_studio.session.insert_clip(
            free_studio.session.tracks[0].id,
            Clip::new(PathBuf::from("clip.wav"), 20_000, 0, 10_000),
        );
        free_studio.preferences.snap = false;
        free_studio.preferences.auto_overlap = false;
        drag_with_modifiers(&ctx, &mut free_studio, start, end, egui::Modifiers::ALT);
        let clips = &free_studio.session.tracks[0].clips;
        assert!(clips.iter().any(|clip| clip.start == 12_500));
        assert!(
            clips
                .iter()
                .any(|clip| clip.end() > 12_500 && clip.start == 0)
        );
    }

    #[test]
    fn dragging_a_clip_onto_the_new_track_target_creates_a_track() {
        let ctx = Context::default();
        let (mut studio, _) = setup_clip_studio(&[(0, 48_000)]);
        studio.preferences.snap = false;
        let start = pos2(HEADER + 20.0, ROW0_Y);
        let end = pos2(HEADER + 20.0, RULER + ROW + ROW / 2.0);
        drag(&ctx, &mut studio, start, end);
        assert_eq!(studio.session.tracks.len(), 2);
        assert!(studio.session.tracks[0].clips.is_empty());
        assert_eq!(studio.session.tracks[1].clips.len(), 1);
        assert_eq!(studio.session.tracks[1].clips[0].start, 0);
    }

    #[test]
    fn dragging_a_clip_fade_handle_sets_the_fade_length() {
        let ctx = Context::default();
        let (mut studio, _) = setup_clip_studio(&[(0, 96_000)]);
        let handle_y = RULER + 4.0 + CLIP_HEADER_HEIGHT + 2.0;
        let start = pos2(HEADER + 3.0, handle_y);
        let end = pos2(HEADER + 100.0, handle_y);
        drag(&ctx, &mut studio, start, end);
        assert_eq!(studio.session.tracks[0].clips[0].fade_in, 50_000);
        drag(
            &ctx,
            &mut studio,
            pos2(HEADER + 100.0, handle_y),
            pos2(HEADER + 120.0, handle_y),
        );
        assert_eq!(studio.session.tracks[0].clips[0].fade_in, 60_000);
        assert_eq!(studio.session.tracks[0].clips[0].start, 0);
    }

    #[test]
    fn dragging_a_collapsed_song_keeps_stems_aligned() {
        let ctx = Context::default();
        let (mut studio, ids) = setup_clip_studio(&[(0, 96_000)]);
        studio.preferences.snap = false;
        studio.preferences.single_track_stems = true;
        let source = studio.clip(ids[0]).unwrap().clone();
        let child = studio.session.add_track("Bass stem".into());
        studio.session.track_mut(child).unwrap().stem_source = Some(source.id);
        let stem = studio
            .session
            .insert_clip(child, Clip::new(source.path, 0, 0, 96_000))
            .unwrap();

        let start = pos2(HEADER + 50.0, ROW0_Y);
        drag(&ctx, &mut studio, start, start + vec2(96.0, 0.0));
        assert_eq!(studio.clip(ids[0]).unwrap().start, 48_000);
        assert_eq!(studio.clip(stem).unwrap().start, 48_000);
    }

    #[test]
    fn track_effects_button_targets_its_own_track_without_reselecting() {
        let ctx = Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        let first = studio.session.add_track("One".into());
        let second = studio.session.add_track("Two".into());
        studio.track = Some(first);

        let fx = pos2(HEADER - 50.0, RULER + ROW + 37.0);
        drag(&ctx, &mut studio, fx, fx);
        assert_eq!(crate::effects::active_track(&ctx), Some(second));
        assert_eq!(studio.track, Some(first));

        let fx = pos2(HEADER - 50.0, RULER + 37.0);
        drag(&ctx, &mut studio, fx, fx);
        assert_eq!(crate::effects::active_track(&ctx), Some(first));
        drag(&ctx, &mut studio, fx, fx);
        assert_eq!(crate::effects::active_track(&ctx), None);
    }

    #[test]
    fn dragging_track_headers_reorders_and_renumbers_tracks() {
        let ctx = Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        let t0 = studio.session.add_track("One".into());
        let t1 = studio.session.add_track("Two".into());
        let t2 = studio.session.add_track("Three".into());
        let start = pos2(100.0, RULER + 30.0);
        let end = pos2(100.0, RULER + 2.75 * ROW);
        drag(&ctx, &mut studio, start, end);
        assert_eq!(studio.session.tracks.len(), 3);
        assert_eq!(studio.session.tracks[0].id, t1);
        assert_eq!(studio.session.tracks[1].id, t2);
        assert_eq!(studio.session.tracks[2].id, t0);
        let dialogs = NoopDialogs;
        studio.run(Action::Undo, &dialogs);
        assert_eq!(studio.session.tracks[0].id, t0);
        assert_eq!(studio.session.tracks[2].id, t2);
    }

    #[test]
    fn wheel_zooms_around_pointer_and_shift_wheel_pans() {
        let ctx = Context::default();
        let dialogs = NoopDialogs;
        let mut studio = Studio::with_preferences(Preferences::default());
        let pointer = pos2(400.0, 140.0);
        let send = |modifiers: egui::Modifiers, delta: f32, studio: &mut Studio| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 620.0))),
                    modifiers,
                    events: vec![
                        egui::Event::PointerMoved(pointer),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: vec2(0.0, delta),
                            modifiers,
                        },
                    ],
                    ..egui::RawInput::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| arrangement(studio, ui, &mut None, None));
                },
            );
        };
        send(egui::Modifiers::NONE, 0.0, &mut studio);
        send(egui::Modifiers::NONE, 6.0, &mut studio);
        assert_eq!(studio.zoom, 96.0);
        assert_eq!(studio.view_start, 0);
        studio.preferences.zoom_anchor = ZoomAnchor::Pointer;
        let anchor = f64::from(pointer.x - HEADER) * f64::from(SAMPLE_RATE);
        let before = anchor / f64::from(studio.zoom);
        send(egui::Modifiers::COMMAND, 6.0, &mut studio);
        assert!(studio.zoom > 96.0);
        let after = studio.view_start as f64 + anchor / f64::from(studio.zoom);
        assert!((before - after).abs() <= 1.0);
        let zoom = studio.zoom;
        let start = studio.view_start;
        send(egui::Modifiers::SHIFT, -6.0, &mut studio);
        assert!(studio.view_start > start);
        assert_eq!(studio.zoom, zoom);
        send(egui::Modifiers::SHIFT, 6.0, &mut studio);
        assert_eq!(studio.view_start, start);
        send(egui::Modifiers::COMMAND, -6.0, &mut studio);
        assert!((studio.zoom - 96.0).abs() < 0.001);
        studio.preferences.zoom_anchor = ZoomAnchor::Playhead;
        studio.cursor = 170_000;
        let pixel = (studio.cursor - studio.view_start) as f64 * f64::from(studio.zoom)
            / f64::from(SAMPLE_RATE);
        send(egui::Modifiers::COMMAND, 6.0, &mut studio);
        let after = (studio.cursor - studio.view_start) as f64 * f64::from(studio.zoom)
            / f64::from(SAMPLE_RATE);
        assert!((pixel - after).abs() <= 0.01);
        studio.cursor = 1_000_000;
        studio.run(Action::ZoomIn, &dialogs);
        let after = (studio.cursor - studio.view_start) as f64 * f64::from(studio.zoom)
            / f64::from(SAMPLE_RATE);
        assert!((after - f64::from(studio.timeline_width) / 2.0).abs() <= 0.01);
    }

    #[test]
    fn file_drop_imports_at_the_exact_position_in_a_lane_or_new_track() -> Result<()> {
        let ctx = Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("drop.wav");
        let length = 4800;
        let audio = Library::from([(path.clone(), Arc::new(Audio::new(vec![[0.25; 2]; length])))]);
        let mut fixture = Track::new("Fixture".into(), 0);
        fixture.clips.push(Clip::new(path.clone(), 0, 0, length));
        let mix = Mix::new(&Session::with_tracks(vec![fixture]), &audio);
        storage::export(&path, &mix)?;
        studio.session.add_track("Existing track".into());

        let render = |studio: &mut Studio, drop: Option<FileDrop>| {
            let mut drop = drop;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 620.0))),
                    ..egui::RawInput::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            arrangement(studio, ui, &mut None, drop.take());
                        });
                },
            );
        };
        let wait_for_import = |studio: &mut Studio| {
            assert!(studio.pending.is_some());
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while studio.pending.is_some() && std::time::Instant::now() < deadline {
                studio.poll();
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            assert!(studio.pending.is_none());
        };

        render(&mut studio, None);
        // Enter over the track list from the left, then continue onto the timeline.
        render(
            &mut studio,
            Some(FileDrop {
                position: Some(pos2(40.0, ROW0_Y)),
                paths: Vec::new(),
            }),
        );
        // x = HEADER + 100 px => 50 000 frames at 96 px/s.
        render(
            &mut studio,
            Some(FileDrop {
                position: Some(pos2(HEADER + 100.0, ROW0_Y)),
                paths: vec![path.clone(), path.clone()],
            }),
        );
        wait_for_import(&mut studio);
        assert_eq!(studio.session.tracks.len(), 1);
        assert_eq!(studio.session.tracks[0].clips[0].start, 50_000);
        assert_eq!(studio.session.tracks[0].clips[1].start, 54_800);

        // Enter from the right and drop below the existing tracks.
        render(
            &mut studio,
            Some(FileDrop {
                position: Some(pos2(980.0, RULER + ROW + 10.0)),
                paths: Vec::new(),
            }),
        );
        render(
            &mut studio,
            Some(FileDrop {
                position: Some(pos2(HEADER + 200.0, RULER + ROW + 10.0)),
                paths: vec![path.clone()],
            }),
        );
        wait_for_import(&mut studio);
        assert_eq!(studio.session.tracks.len(), 2);
        assert_eq!(studio.session.tracks[1].clips[0].start, 100_000);

        // Dropping exactly on the timeline start (the lane boundary) creates a new track at 0.
        render(
            &mut studio,
            Some(FileDrop {
                position: Some(pos2(HEADER, RULER + 2.0 * ROW + 10.0)),
                paths: vec![path],
            }),
        );
        wait_for_import(&mut studio);
        assert_eq!(studio.session.tracks.len(), 3);
        assert_eq!(studio.session.tracks[2].clips[0].start, 0);
        Ok(())
    }

    #[test]
    fn disabled_drag_drop_blocks_clip_and_file_drags() {
        let ctx = Context::default();
        let (mut studio, _) = setup_clip_studio(&[(0, 96_000)]);
        studio.preferences.drag_drop = false;
        drag(
            &ctx,
            &mut studio,
            pos2(HEADER + 50.0, ROW0_Y),
            pos2(HEADER + 200.0, ROW0_Y),
        );
        assert_eq!(studio.session.tracks[0].clips[0].start, 0);
        let mut drop = Some(FileDrop {
            position: Some(pos2(HEADER + 100.0, ROW0_Y)),
            paths: vec![PathBuf::from("blocked.wav")],
        });
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 620.0))),
                ..egui::RawInput::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        arrangement(&mut studio, ui, &mut None, drop.take());
                    });
            },
        );
        assert!(studio.pending.is_none());
        assert_eq!(studio.status, "Drag and drop is disabled in Settings");
    }

    #[test]
    fn file_drop_is_cancelled_when_released_over_the_track_list() {
        let ctx = Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        let path = PathBuf::from("cancel.wav");
        let render = |studio: &mut Studio, drop: Option<FileDrop>| {
            let mut drop = drop;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 620.0))),
                    ..egui::RawInput::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            arrangement(studio, ui, &mut None, drop.take());
                        });
                },
            );
        };
        // A drop that ends on the track list still cancels.
        render(
            &mut studio,
            Some(FileDrop {
                position: Some(pos2(HEADER + 100.0, ROW0_Y)),
                paths: Vec::new(),
            }),
        );
        render(
            &mut studio,
            Some(FileDrop {
                position: Some(pos2(40.0, ROW0_Y)),
                paths: vec![path],
            }),
        );
        assert!(studio.pending.is_none());
        assert!(studio.session.tracks.is_empty());
        assert_eq!(studio.status, "Import cancelled");
    }

    #[test]
    fn sample_view_keeps_adjacent_samples_distinct_near_the_end_of_a_long_project() {
        let start = MAX_FRAMES - 20;
        let axis = TimelineAxis {
            left: 236.0,
            start,
            scale: 12.0,
        };
        let bounds = Rect::from_min_max(pos2(260.0, 0.0), pos2(284.0, 80.0));
        assert_eq!(
            axis.visible_samples(bounds, start, 20),
            start + 1..start + 5
        );
        assert_eq!(
            axis.x((start + 3) as f64) - axis.x((start + 2) as f64),
            12.0
        );
        assert_eq!(axis.frame(272.0) as usize, start + 3);
    }

    #[test]
    fn select_tool_can_edit_a_clip_after_tempo_detection_fails() {
        let ctx = Context::default();
        let dialogs = NoopDialogs;
        let mut studio = Studio::with_preferences(Preferences::default());
        let path = PathBuf::from("no-beat.wav");
        let length = 2 * SAMPLE_RATE as usize;
        studio
            .audio
            .insert(path.clone(), Arc::new(Audio::new(vec![[0.0; 2]; length])));
        let track_id = studio.session.add_track("No beat".into());
        let clip_id = studio
            .session
            .insert_clip(track_id, Clip::new(path, 0, 0, length))
            .unwrap();
        studio.range_tool = true;
        let (sender, receiver) = std::sync::mpsc::channel();
        sender.send(Ok(Job::Detected(None))).unwrap();
        studio.pending = Some(receiver);
        studio.poll();
        assert!(studio.status.starts_with("Tempo unclear"));
        // 100 px at 96 px/s is 50 000 frames.
        let click = pos2(HEADER + 100.0, ROW0_Y);
        for pressed in [None, Some(true), Some(false)] {
            let mut events = vec![egui::Event::PointerMoved(click)];
            if let Some(pressed) = pressed {
                events.push(egui::Event::PointerButton {
                    pos: click,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 620.0))),
                    events,
                    ..egui::RawInput::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| arrangement(&mut studio, ui, &mut None, None));
                },
            );
        }
        assert_eq!(studio.selected, Some(clip_id));
        assert!(
            studio.can_edit(Action::Cut)
                && studio.can_edit(Action::Copy)
                && studio.can_edit(Action::Split)
        );
        studio.run(Action::Copy, &dialogs);
        assert!(studio.can_edit(Action::Paste));
        studio.run(Action::Split, &dialogs);
        assert_eq!(studio.session.tracks[0].clips[0].end(), 50_000);
        assert_eq!(studio.session.tracks[0].clips[1].offset, 50_000);
    }
}
