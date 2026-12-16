pub mod grid;
pub mod waveform;

use crate::{
    file_drop::FileDrop,
    theme::{Palette, color},
    timeline::{
        grid::{TimelineAxis, paint_timeline_grid, time},
        waveform::{ClipAppearance, paint_clip},
    },
    widgets::{capsule_divider, mini_badge, segmented_pair},
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};
use waverust_app::{ClipDrag, ImportTarget, Studio, editing::TrackEdit};
use waverust_core::{Action, ClipId, MAX_FRAMES, SAMPLE_RATE};

const HEADER: f32 = 202.0;
const ROW: f32 = 100.0;
const RULER: f32 = 36.0;

pub fn arrangement(
    studio: &mut Studio,
    ui: &mut Ui,
    command: &mut Option<Action>,
    file_drop: Option<FileDrop>,
) {
    let palette = Palette::new(&studio.preferences);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        if ui
            .button(RichText::new("+ Track").size(12.0))
            .on_hover_text("Add a new audio track")
            .clicked()
        {
            *command = Some(Action::AddTrack);
        }
        capsule_divider(ui, &palette);
        if segmented_pair(ui, &palette, "Move", "Select", studio.range_tool).is_some() {
            *command = Some(Action::RangeTool);
        }
        capsule_divider(ui, &palette);
        for (label, action, hint) in [
            ("Cut", Action::Cut, "Click a clip or drag a time range"),
            ("Copy", Action::Copy, "Click a clip or drag a time range"),
            ("Paste", Action::Paste, "Copy or cut audio first"),
            ("Split", Action::Split, "Place the playhead inside a clip"),
            (
                "Keep range",
                Action::Crop,
                "Drag a time range that contains audio",
            ),
            (
                "Ripple delete",
                Action::RippleDelete,
                "Drag a time range to delete",
            ),
        ] {
            if ui
                .add_enabled(
                    studio.can_edit(action),
                    egui::Button::new(RichText::new(label).size(12.0)),
                )
                .on_disabled_hover_text(hint)
                .on_hover_text(action.label())
                .clicked()
            {
                *command = Some(action);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if ui
                .button(RichText::new("Fit").size(12.0))
                .on_hover_text("Fit selection or project")
                .clicked()
            {
                *command = Some(Action::ZoomFit);
            }
            if ui
                .button(RichText::new("+").size(12.0))
                .on_hover_text("Zoom in")
                .clicked()
            {
                *command = Some(Action::ZoomIn);
            }
            if ui
                .button(RichText::new("−").size(12.0))
                .on_hover_text("Zoom out")
                .clicked()
            {
                *command = Some(Action::ZoomOut);
            }
            ui.label(RichText::new("Zoom").size(11.5).color(palette.muted));
        });
    });

    let width = ui.available_width();
    let timeline_width = (width - HEADER).max(1.0);
    studio.timeline_width = timeline_width;
    let viewport = ui.available_rect_before_wrap();
    let pointer = ui.input(|input| input.pointer.hover_pos());
    let mut pan = 0.0;
    if ui.rect_contains_pointer(viewport)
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
            studio.zoom_timeline(factor, Some(pointer.x - viewport.left() - HEADER));
            pan = horizontal;
        }
    }
    let scale = studio.zoom / SAMPLE_RATE as f32;
    let visible = (timeline_width / scale) as usize;
    let was_visible =
        studio.cursor >= studio.view_start && studio.cursor <= studio.view_start + visible;
    if studio.playing && studio.follow_playhead && !was_visible {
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
    if studio.drag.is_some()
        && let Some(p) = ui.input(|i| i.pointer.interact_pos())
    {
        let rect = ui.max_rect();
        let left = rect.left() + HEADER;
        let right = rect.right();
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

    egui::TopBottomPanel::bottom("timeline_scroll")
        .frame(
            Frame::new()
                .fill(palette.chrome)
                .stroke(Stroke::new(1.0_f32, palette.hairline))
                .inner_margin(Margin::symmetric(8, 3)),
        )
        .show_inside(ui, |ui| {
            ui.spacing_mut().slider_width = ui.available_width() - 8.0;
            let response = ui
                .add_enabled(
                    max_start > 0,
                    egui::Slider::new(&mut studio.view_start, 0..=max_start).show_value(false),
                )
                .on_hover_text("Timeline position · Shift + scroll to pan");
            if response.changed() {
                studio.follow_playhead = false;
            }
        });
    ui.add_space(4.0);

    let count = studio.session.tracks.len();
    let mut import_target = None;
    let mut remove_track = None;
    let body_height = ui.available_height();
    egui::ScrollArea::vertical()
        .scroll_source(
            egui::scroll_area::ScrollSource::SCROLL_BAR
                | egui::scroll_area::ScrollSource::MOUSE_WHEEL,
        )
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let height = (RULER + ROW * (count + 1) as f32).max(body_height);
            let size = vec2(width, height);
            let (_, rect) = ui.allocate_space(size);
            let x = rect.left() + HEADER;
            let grid = Rect::from_min_max(pos2(x, rect.top()), rect.right_bottom());
            let ruler = Rect::from_min_size(grid.min, vec2(timeline_width, RULER));
            let track_header_top = Rect::from_min_size(
                rect.min,
                vec2(HEADER - 6.0, RULER),
            );
            let lanes = Rect::from_min_size(
                ruler.left_bottom(),
                vec2(timeline_width, ROW * count.max(1) as f32),
            );
            let drop_zone =
                Rect::from_min_max(ruler.left_bottom(), grid.max).intersect(ui.clip_rect());
            let painter = ui.painter_at(grid);
            let axis = TimelineAxis {
                left: x,
                start: studio.view_start,
                scale: f64::from(studio.zoom) / f64::from(SAMPLE_RATE),
            };
            let x_for_frame = |frame: usize| axis.x(frame as f64);
            let frame_for_x = |x: f32| axis.frame(x).round() as usize;
            let cursor_x = x_for_frame(studio.cursor);

            // Top-left header cell above track list
            ui.painter().rect_filled(track_header_top, 4, palette.chrome);
            ui.painter().rect_stroke(
                track_header_top,
                4,
                Stroke::new(1.0_f32, palette.hairline),
                StrokeKind::Inside,
            );
            ui.painter().text(
                pos2(track_header_top.left() + 10.0, track_header_top.center().y),
                Align2::LEFT_CENTER,
                "Tracks",
                FontId::proportional(12.5),
                palette.text,
            );
            ui.painter().text(
                pos2(track_header_top.right() - 10.0, track_header_top.center().y),
                Align2::RIGHT_CENTER,
                format!("{count}"),
                FontId::monospace(11.0),
                palette.muted,
            );

            // Ruler surface & grid
            painter.rect_filled(ruler, 0, palette.chrome);
            painter.line_segment(
                [ruler.left_bottom(), ruler.right_bottom()],
                Stroke::new(1.0_f32, palette.hairline),
            );
            paint_timeline_grid(&painter, axis, ruler, lanes.bottom(), &studio.session, &palette);

            let ruler_response = ui
                .interact(ruler, ui.id().with("ruler"), Sense::click_and_drag())
                .on_hover_text(
                    "Click to seek. Drag to select a time range on the active track.",
                );
            if ruler_response.drag_started()
                && let Some(press) = ui.input(|i| i.pointer.press_origin())
            {
                studio.range_start = Some(frame_for_x(press.x));
            }
            let mut drag_range = if ruler_response.dragged() || ruler_response.drag_stopped() {
                studio
                    .range_start
                    .zip(ui.input(|i| i.pointer.interact_pos()).map(|p| frame_for_x(p.x)))
            } else {
                None
            };
            let seek = ruler_response
                .interact_pointer_pos()
                .filter(|_| ruler_response.clicked())
                .map(|p| frame_for_x(p.x));
            let mut finish_range = ruler_response.drag_stopped();
            let pending = studio.pending.is_some();
            let mut selected: Option<(usize, Option<ClipId>, Option<usize>)> = None;
            let mut edit = None;
            let mut clip_press = None;
            let extend = ui.input(|i| i.modifiers.shift);
            let free = ui.input(|i| i.modifiers.alt);
            let released = ui.input(|i| i.pointer.any_released());
            let pointer = ui.input(|i| i.pointer.interact_pos());
            let mut range_row = None;
            let layout = egui::Layout::top_down(egui::Align::Min);
            let solo_active = studio.session.solo_active();

            for row in 0..count {
                let y = lanes.top() + row as f32 * ROW;
                let lane = Rect::from_min_size(pos2(x, y), vec2(timeline_width, ROW));
                let header = Rect::from_min_size(
                    pos2(rect.left(), y + 2.0),
                    vec2(HEADER - 6.0, ROW - 4.0),
                );
                if !ui.is_rect_visible(header.union(lane)) {
                    continue;
                }
                let track = &studio.session.tracks[row];
                let track_id = track.id;
                let audible = track.is_audible(solo_active);
                let tint = if audible {
                    color(track.color)
                } else {
                    palette.inactive_track()
                };
                let is_active_track = studio.track == Some(track_id);

                if !audible {
                    painter.rect_filled(lane, 0, palette.inactive_track().gamma_multiply(0.14));
                } else if is_active_track {
                    painter.rect_filled(lane, 0, tint.gamma_multiply(0.05));
                }

                let header_fill = if is_active_track {
                    palette.chrome.lerp_to_gamma(tint, 0.14)
                } else if !audible {
                    palette.canvas.lerp_to_gamma(palette.inactive_track(), 0.22)
                } else {
                    palette.chrome
                };
                let header_border = if is_active_track {
                    tint.gamma_multiply(0.6)
                } else {
                    palette.hairline
                };
                ui.painter().rect_filled(header, 4, header_fill);
                ui.painter()
                    .rect_stroke(header, 4, Stroke::new(1.0_f32, header_border), StrokeKind::Inside);
                ui.painter().rect_filled(
                    Rect::from_min_size(header.min, vec2(4.0, header.height())),
                    CornerRadius {
                        nw: 4,
                        ne: 0,
                        sw: 4,
                        se: 0,
                    },
                    tint,
                );

                let mut header_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("track", track_id))
                        .max_rect(header.shrink2(vec2(10.0, 6.0)))
                        .layout(layout),
                );
                let mut name_buf = track.name.clone();
                let mut gain = track.gain;
                let mut mute = track.mute;
                let mut solo = track.solo;
                let mut track_color = track.color;
                let mut waveform_color = track.waveform;
                let mut changed = false;
                let header_selected = studio.is_track_selected(track_id);
                let clip_count = track.clips.len();

                header_ui.add_enabled_ui(!pending, |ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    ui.horizontal(|ui| {
                        let num_fill = if header_selected {
                            tint.gamma_multiply(0.32)
                        } else {
                            palette.recessed
                        };
                        if ui
                            .add_sized(
                                [24.0, 20.0],
                                egui::Button::new(
                                    RichText::new(format!("{:02}", row + 1))
                                        .monospace()
                                        .size(11.0)
                                        .color(if header_selected {
                                            palette.text
                                        } else {
                                            palette.muted
                                        }),
                                )
                                .fill(num_fill)
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if header_selected {
                                        tint
                                    } else {
                                        palette.hairline
                                    },
                                ))
                                .corner_radius(CornerRadius::same(3)),
                            )
                            .on_hover_text(
                                "Select all clips on this track · Shift-click to add or remove a track",
                            )
                            .clicked()
                        {
                            selected = Some((row, None, None));
                        }
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut name_buf)
                                    .frame(false)
                                    .desired_width(104.0),
                            )
                            .changed();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !pending,
                                    egui::Button::new(
                                        RichText::new("×").size(12.0).color(palette.muted),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .small(),
                                )
                                .on_hover_text("Remove track")
                                .clicked()
                            {
                                remove_track = Some(row);
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        if mini_badge(ui, &palette, "M", mute, palette.mute, "Mute").clicked() {
                            mute = !mute;
                            changed = true;
                        }
                        if mini_badge(ui, &palette, "S", solo, palette.solo, "Solo").clicked() {
                            solo = !solo;
                            changed = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            Frame::new()
                                .fill(palette.recessed)
                                .stroke(Stroke::new(1.0_f32, palette.hairline))
                                .corner_radius(CornerRadius::same(3))
                                .inner_margin(Margin::symmetric(5, 1))
                                .show(ui, |ui| {
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut gain)
                                                .range(0.0..=2.0)
                                                .speed(0.01)
                                                .fixed_decimals(2)
                                                .prefix("Gain "),
                                        )
                                        .changed();
                                });
                        });
                    });
                    ui.horizontal(|ui| {
                        changed |= ui
                            .color_edit_button_srgb(&mut track_color)
                            .on_hover_text("Track and clip color")
                            .changed();
                        changed |= ui
                            .color_edit_button_srgb(&mut waveform_color)
                            .on_hover_text("Waveform color")
                            .changed();
                        ui.label(
                            RichText::new("Track / Wave")
                                .color(palette.muted)
                                .size(10.5),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let tag = if mute {
                                "Muted".into()
                            } else if !audible {
                                "Dimmed".into()
                            } else if clip_count == 1 {
                                "1 clip".into()
                            } else {
                                format!("{clip_count} clips")
                            };
                            ui.label(RichText::new(tag).monospace().size(10.0).color(palette.muted));
                        });
                    });
                });
                if changed {
                    edit = Some((
                        row,
                        TrackEdit {
                            name: name_buf,
                            gain,
                            mute,
                            solo,
                            color: track_color,
                            waveform: waveform_color,
                        },
                    ));
                }

                painter.line_segment(
                    [lane.left_bottom(), lane.right_bottom()],
                    Stroke::new(1.0_f32, palette.hairline),
                );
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
                        finish_range |= lane_response.drag_stopped();
                    }
                }

                for clip in &track.clips {
                    let bounds = Rect::from_min_max(
                        pos2(x_for_frame(clip.start), y + 6.0),
                        pos2(
                            x_for_frame(clip.end()).max(x_for_frame(clip.start) + 4.0),
                            y + ROW - 6.0,
                        ),
                    );
                    let shown = bounds.intersect(lane);
                    if !shown.is_positive() {
                        continue;
                    }
                    let active =
                        studio.selected == Some(clip.id) || studio.group.contains(&clip.id);
                    paint_clip(
                        &painter,
                        shown,
                        axis,
                        &studio.audio,
                        &palette,
                        ClipAppearance {
                            track,
                            clip,
                            start: clip.start,
                            selected: active,
                            audible,
                            moving: false,
                        },
                    );

                    if studio.range_tool {
                        continue;
                    }
                    let response = ui.interact(
                        shown,
                        ui.id().with(("clip", clip.id)),
                        Sense::click_and_drag(),
                    );
                    let response = response.on_hover_text(
                        "Drag to move · Shift-click to group · Alt-drag for free placement",
                    );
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
                        && let Some(press) = ui.input(|i| i.pointer.press_origin())
                    {
                        clip_press = Some(ClipDrag {
                            anchor: clip.id,
                            press_frame: frame_for_x(press.x),
                        });
                    }
                }
            }

            let new_track_top = ruler.bottom() + count as f32 * ROW;
            let new_track = Rect::from_min_size(pos2(x, new_track_top), vec2(timeline_width, ROW))
                .intersect(drop_zone);
            if new_track.is_positive() {
                let drop_card = new_track.shrink(6.0);
                painter.rect_filled(drop_card, 4, palette.recessed.gamma_multiply(0.55));
                painter.rect_stroke(
                    drop_card,
                    4,
                    Stroke::new(1.0_f32, palette.hairline),
                    StrokeKind::Inside,
                );
                painter.text(
                    drop_card.center(),
                    Align2::CENTER_CENTER,
                    "+ Drop audio to create a track",
                    FontId::proportional(13.0),
                    palette.muted,
                );
            }
            if let Some(position) = file_drop.as_ref().and_then(|drop| drop.position)
                && drop_zone.contains(position)
                && ui
                    .ctx()
                    .layer_id_at(position)
                    .is_none_or(|layer| layer == ui.layer_id())
            {
                let row = ((position.y - ruler.bottom()) / ROW) as usize;
                let frame = frame_for_x(position.x);
                if !pending && frame < MAX_FRAMES {
                    let top = if row < count {
                        import_target = Some(ImportTarget::Track { row, frame });
                        ruler.bottom() + row as f32 * ROW
                    } else {
                        import_target = Some(ImportTarget::NewTracks { frame });
                        new_track_top
                    };
                    let bounds = Rect::from_min_size(pos2(x, top), vec2(timeline_width, ROW))
                        .intersect(drop_zone);
                    let accent = palette.accent;
                    painter.rect_filled(bounds, 4, accent.gamma_multiply(0.14));
                    painter.rect_stroke(
                        bounds,
                        4,
                        Stroke::new(1.0_f32, accent.gamma_multiply(0.65)),
                        StrokeKind::Inside,
                    );
                    let guide_x = x_for_frame(frame);
                    painter.line_segment(
                        [pos2(guide_x, drop_zone.top()), pos2(guide_x, bounds.bottom())],
                        Stroke::new(2.0_f32, accent),
                    );
                    painter.text(
                        position + vec2(10.0, -9.0),
                        Align2::LEFT_BOTTOM,
                        format!(
                            "{} · {}",
                            if row < count {
                                "Insert audio"
                            } else {
                                "New track"
                            },
                            time(frame)
                        ),
                        FontId::monospace(12.5),
                        palette.text,
                    );
                }
            }
            if let Some(drag) = clip_press {
                if studio.selected != Some(drag.anchor)
                    && !studio.group.contains(&drag.anchor)
                    && let Some((row, _)) = studio.clip_location(drag.anchor)
                {
                    studio.pick_clips(row, Some(drag.anchor), false);
                }
                studio.range = None;
                studio.drag = Some(drag);
            }
            let destination = studio
                .drag
                .as_ref()
                .zip(pointer)
                .filter(|(_, p)| lanes.contains(*p))
                .and_then(|(drag, p)| {
                    let (anchor_row, _) = studio.clip_location(drag.anchor)?;
                    let target = ((p.y - lanes.top()) / ROW) as usize;
                    let movement = studio.plan_clip_move(
                        drag.anchor,
                        target.min(count.saturating_sub(1)) as isize - anchor_row as isize,
                        frame_for_x(p.x) as isize - drag.press_frame as isize,
                        (studio.preferences.snap && !free).then_some((8.0 / scale) as usize),
                    );
                    Some((drag.anchor, movement))
                });
            if let Some((anchor, movement)) = destination {
                let ids = studio.moving_clips();
                for id in ids {
                    if let Some((old_row, _)) = studio.clip_location(id)
                        && let Some(clip) = studio.clip(id)
                    {
                        let start = (clip.start as isize + movement.frames) as usize;
                        let row = (old_row as isize + movement.rows) as usize;
                        let top = lanes.top() + row as f32 * ROW;
                        let left = x_for_frame(start);
                        let bounds = Rect::from_min_size(
                            pos2(left, top + 6.0),
                            vec2((clip.length as f32 * scale).max(4.0), ROW - 12.0),
                        );
                        let track = &studio.session.tracks[row];
                        paint_clip(
                            &painter,
                            bounds.intersect(lanes),
                            axis,
                            &studio.audio,
                            &palette,
                            ClipAppearance {
                                track,
                                clip,
                                start,
                                selected: true,
                                audible: track.is_audible(solo_active),
                                moving: true,
                            },
                        );
                    }
                }
                if let Some(guide) = movement.guide {
                    let x = x_for_frame(guide);
                    painter.line_segment(
                        [pos2(x, ruler.top()), pos2(x, lanes.bottom())],
                        Stroke::new(1.5_f32, palette.accent),
                    );
                }
                if let Some(p) = pointer
                    && let Some(clip) = studio.clip(anchor)
                {
                    let start = (clip.start as isize + movement.frames) as usize;
                    painter.text(
                        p + vec2(10.0, -13.0),
                        Align2::LEFT_BOTTOM,
                        time(start),
                        FontId::monospace(12.5),
                        palette.text,
                    );
                }
            }
            if let Some((a, b)) = drag_range.or(studio.range) {
                let from = a.min(b);
                let to = a.max(b);
                let left = x_for_frame(from);
                let right = x_for_frame(to);
                let shade = palette.accent.gamma_multiply(0.20);
                let top = lanes.top()
                    + range_row.unwrap_or_else(|| studio.active_track_index()) as f32 * ROW;

                // Transit-style selection bracket pill along top of ruler
                let bracket = Rect::from_min_max(
                    pos2(left, ruler.top() + 2.0),
                    pos2(right, ruler.top() + 14.0),
                )
                .intersect(ruler);
                if bracket.is_positive() {
                    painter.rect_filled(bracket, 3, palette.accent);
                    if bracket.width() >= 68.0 {
                        painter.with_clip_rect(bracket.shrink2(vec2(4.0, 0.0))).text(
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
                    pos2(right, (top + ROW).min(lanes.bottom())),
                )
                .intersect(grid);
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
            if (grid.left()..=grid.right()).contains(&cursor_x) {
                let cursor = palette.playhead;
                painter.line_segment(
                    [pos2(cursor_x, ruler.top() + 8.0), pos2(cursor_x, grid.bottom())],
                    Stroke::new(1.5_f32, cursor),
                );
                // Crisp Transit-style downward pentagon playhead cap
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        pos2(cursor_x - 5.0, ruler.top() + 1.0),
                        pos2(cursor_x + 5.0, ruler.top() + 1.0),
                        pos2(cursor_x + 5.0, ruler.top() + 6.0),
                        pos2(cursor_x, ruler.top() + 11.0),
                        pos2(cursor_x - 5.0, ruler.top() + 6.0),
                    ],
                    cursor,
                    Stroke::NONE,
                ));
            }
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
            if released {
                studio.drag = None;
                if let Some((anchor, movement)) = destination {
                    studio.apply_clip_move(anchor, movement);
                }
            } else if !ui.input(|i| i.pointer.primary_down()) {
                studio.drag = None;
            }
            if let Some((row, track_edit)) = edit {
                studio.edit_track(row, track_edit);
            }
            if let Some(row) = remove_track {
                studio.remove_track_at(row);
            }
        });

    if let Some(drop) = file_drop
        && !drop.paths.is_empty()
    {
        if let Some(target) = import_target {
            studio.import(drop.paths, target);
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
        drag(&ctx, &mut studio, pos2(300.0, 140.0), pos2(396.0, 240.0));
        assert!(studio.session.tracks[0].clips.is_empty());
        assert_eq!(
            studio.session.tracks[1].clips[0].start,
            SAMPLE_RATE as usize
        );
    }

    #[test]
    fn selection_tool_draws_a_range_on_the_target_track() {
        let ctx = Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        studio.session.add_track("One".into());
        let t1 = studio.session.add_track("Two".into());
        studio.range_tool = true;
        drag(&ctx, &mut studio, pos2(300.0, 240.0), pos2(396.0, 240.0));
        assert_eq!(studio.track, Some(t1));
        assert_eq!(studio.active_track_index(), 1);
        let (from, to) = studio.range.unwrap();
        assert_eq!(to - from, SAMPLE_RATE as usize);
    }

    fn drag(ctx: &Context, studio: &mut Studio, start: egui::Pos2, end: egui::Pos2) {
        let mut frame = |events| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 620.0))),
                    events,
                    ..egui::RawInput::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .show(ctx, |ui| arrangement(studio, ui, &mut None, None));
                },
            );
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(Vec::new());
        frame(vec![egui::Event::PointerMoved(start)]);
        frame(vec![button(start, true)]);
        frame(vec![egui::Event::PointerMoved(end)]);
        frame(vec![button(end, false)]);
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
                        .show(ctx, |ui| arrangement(studio, ui, &mut None, None));
                },
            );
        };
        send(egui::Modifiers::NONE, 0.0, &mut studio);
        send(egui::Modifiers::NONE, 6.0, &mut studio);
        assert_eq!(studio.zoom, 96.0);
        assert_eq!(studio.view_start, 0);
        studio.preferences.zoom_anchor = ZoomAnchor::Pointer;
        let anchor = f64::from(pointer.x - 8.0 - HEADER) * f64::from(SAMPLE_RATE);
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
                    egui::CentralPanel::default().show(ctx, |ui| {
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
        render(
            &mut studio,
            Some(FileDrop {
                position: Some(pos2(310.0, 140.0)),
                paths: vec![path.clone(), path.clone()],
            }),
        );
        wait_for_import(&mut studio);
        assert_eq!(studio.session.tracks.len(), 1);
        assert_eq!(studio.session.tracks[0].clips[0].start, 50_000);
        assert_eq!(studio.session.tracks[0].clips[1].start, 54_800);

        render(
            &mut studio,
            Some(FileDrop {
                position: Some(pos2(410.0, 400.0)),
                paths: vec![path],
            }),
        );
        wait_for_import(&mut studio);
        assert_eq!(studio.session.tracks.len(), 2);
        assert_eq!(studio.session.tracks[1].clips[0].start, 100_000);
        Ok(())
    }

    #[test]
    fn sample_view_keeps_adjacent_samples_distinct_near_the_end_of_a_long_project() {
        let start = MAX_FRAMES - 20;
        let axis = TimelineAxis {
            left: 210.0,
            start,
            scale: 12.0,
        };
        let bounds = Rect::from_min_max(pos2(234.0, 0.0), pos2(258.0, 80.0));
        assert_eq!(
            axis.visible_samples(bounds, start, 20),
            start + 1..start + 5
        );
        assert_eq!(
            axis.x((start + 3) as f64) - axis.x((start + 2) as f64),
            12.0
        );
        assert_eq!(axis.frame(246.0) as usize, start + 3);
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
        let click = pos2(310.0, 140.0);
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
