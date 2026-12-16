use crate::{
    app::{Studio, name},
    preferences::{self, Action, Preferences},
    session::MAX_FRAMES,
    tempo::{SAMPLE_RATE, beat_frames},
};
use eframe::egui::{
    self, Align2, Color32, Context, FontId, Frame, Rect, RichText, Sense, Stroke, StrokeKind, Ui,
    pos2, vec2,
};

const HEADER: f32 = 202.0;
const ROW: f32 = 100.0;
const RULER: f32 = 36.0;
const PANEL: Color32 = Color32::from_rgb(25, 30, 42);
const TEXT: Color32 = Color32::from_rgb(226, 232, 247);
const MUTED: Color32 = Color32::from_rgb(160, 173, 195);

fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

fn choice(ui: &mut Ui, label: &str, action: Action, command: &mut Option<Action>) {
    if ui.button(label).clicked() {
        *command = Some(action);
        ui.close();
    }
}

fn time(frame: usize) -> String {
    let ms = frame as u64 * 1000 / u64::from(SAMPLE_RATE);
    format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll();
        if self.playing || self.pending.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_discard() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect::<Vec<_>>()
        });
        self.import(ctx, dropped, None);
        let mut command = None;
        if let Some(key) = preferences::pressed(ctx) {
            if let Some(action) = self.binding {
                self.apply_binding(action, key);
            } else if !ctx.wants_keyboard_input() {
                command = self
                    .preferences
                    .shortcuts
                    .iter()
                    .find_map(|(&action, binding)| (*binding == key).then_some(action));
            }
        }

        let accent = color(self.preferences.accent);
        let mut visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(TEXT);
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.extreme_bg_color = Color32::from_rgb(16, 20, 29);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(39, 49, 65);
        visuals.widgets.inactive.weak_bg_fill = visuals.widgets.inactive.bg_fill;
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(56, 70, 91);
        visuals.selection.bg_fill = accent.gamma_multiply(0.35);
        ctx.set_visuals(visuals);

        egui::TopBottomPanel::top("top")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("WaveRust").size(23.0).strong().color(accent));
                    ui.separator();
                    ui.label(
                        RichText::new(
                            self.path
                                .as_deref()
                                .map_or_else(|| "Untitled project".into(), name),
                        )
                        .size(15.0),
                    );
                    if self.dirty {
                        ui.label(RichText::new("•").color(accent));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Settings").clicked() {
                            command = Some(Action::Settings);
                        }
                        if ui.button("Export WAV").clicked() {
                            command = Some(Action::Export);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Import audio")
                                        .color(Color32::from_rgb(14, 33, 33))
                                        .strong(),
                                )
                                .fill(accent),
                            )
                            .clicked()
                        {
                            command = Some(Action::Import);
                        }
                    });
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.menu_button("File", |ui| {
                        for action in [Action::New, Action::Open, Action::Save, Action::SaveAs] {
                            choice(ui, action.label(), action, &mut command);
                        }
                    });
                    ui.menu_button("Edit", |ui| {
                        for action in [
                            Action::Undo,
                            Action::Redo,
                            Action::Copy,
                            Action::Paste,
                            Action::Split,
                            Action::TrimStart,
                            Action::TrimEnd,
                            Action::Duplicate,
                            Action::Delete,
                            Action::RemoveTrack,
                            Action::SetBeat,
                        ] {
                            choice(ui, action.label(), action, &mut command);
                        }
                    });
                    ui.separator();
                    if ui
                        .button(if self.playing { "Pause" } else { "▶  Play" })
                        .clicked()
                    {
                        command = Some(Action::Play);
                    }
                    if ui.button("■  Stop").clicked() {
                        command = Some(Action::Stop);
                    }
                    ui.label(
                        RichText::new(time(self.cursor))
                            .monospace()
                            .size(16.0)
                            .color(accent),
                    );
                    ui.separator();
                    let mut bpm = self.session.bpm;
                    if ui
                        .add_enabled(
                            self.pending.is_none(),
                            egui::DragValue::new(&mut bpm)
                                .speed(0.1)
                                .range(60.0..=200.0)
                                .max_decimals(1)
                                .suffix(" BPM"),
                        )
                        .changed()
                    {
                        self.store_undo();
                        self.session.bpm = bpm;
                    }
                    if ui.button("Detect tempo").clicked() {
                        command = Some(Action::Analyze);
                    }
                    if ui
                        .selectable_label(self.preferences.snap, "Snap to beat")
                        .clicked()
                    {
                        command = Some(Action::Snap);
                    }
                });
            });

        egui::TopBottomPanel::bottom("status")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(14, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.pending.is_some() {
                        ui.spinner();
                    }
                    ui.add(egui::Label::new(RichText::new(&self.status).color(MUTED)).truncate())
                        .on_hover_text(&self.status);
                });
            });

        egui::SidePanel::right("library")
            .exact_width(232.0)
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::same(13)),
            )
            .show(ctx, |ui| self.library(ui, &mut command));

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(color(self.preferences.background))
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| self.arrangement(ui, &mut command));

        if self.settings {
            self.settings_panel(ctx);
        }
        if let Some(action) = command {
            self.run(ctx, action);
        }
    }
}

impl Studio {
    fn library(&mut self, ui: &mut Ui, command: &mut Option<Action>) {
        ui.heading("Sample library");
        ui.add_space(8.0);
        if ui.button("Choose folder…").clicked() {
            *command = Some(Action::Library);
        }
        if let Some(folder) = &self.preferences.folder {
            ui.add(egui::Label::new(RichText::new(name(folder)).color(MUTED)).truncate())
                .on_hover_text(folder.display().to_string());
        }
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text("Search samples")
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.sample.is_some(), egui::Button::new("Preview"))
                .clicked()
            {
                *command = Some(Action::Preview);
            }
            if ui
                .add_enabled(
                    self.sample.is_some(),
                    egui::Button::new("Insert at playhead"),
                )
                .clicked()
            {
                *command = Some(Action::Insert);
            }
        });
        ui.separator();
        if self.samples.is_empty() {
            ui.label(
                RichText::new("Choose a local folder with kicks, loops or other audio.")
                    .color(MUTED),
            );
            return;
        }
        let filter = self.search.to_lowercase();
        let visible: Vec<_> = self
            .samples
            .iter()
            .filter(|path| name(path).to_lowercase().contains(&filter))
            .collect();
        if visible.is_empty() {
            ui.label("No matches");
        }
        egui::ScrollArea::vertical().show_rows(ui, 24.0, visible.len(), |ui, range| {
            for path in &visible[range] {
                let response = ui
                    .add_sized(
                        [ui.available_width(), 22.0],
                        egui::Button::new(name(path))
                            .selected(self.sample.as_ref() == Some(path))
                            .truncate(),
                    )
                    .on_hover_text(path.display().to_string());
                if response.clicked() || response.double_clicked() {
                    self.sample = Some((*path).clone());
                }
                if response.double_clicked() {
                    *command = Some(Action::Insert);
                }
            }
        });
    }

    fn arrangement(&mut self, ui: &mut Ui, command: &mut Option<Action>) {
        ui.horizontal(|ui| {
            ui.heading("Arrangement");
            if ui.button("+ Track").clicked() {
                *command = Some(Action::AddTrack);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("+").on_hover_text("Zoom in").clicked() {
                    *command = Some(Action::ZoomIn);
                }
                if ui.button("−").on_hover_text("Zoom out").clicked() {
                    *command = Some(Action::ZoomOut);
                }
                ui.label(RichText::new("Zoom").color(MUTED));
            });
        });
        let width = ui.available_width();
        let timeline_width = (width - HEADER).max(1.0);
        let scale = self.zoom / SAMPLE_RATE as f32;
        let visible = (timeline_width / scale) as usize;
        let was_visible =
            self.cursor >= self.view_start && self.cursor <= self.view_start + visible;
        if self.playing && !was_visible {
            self.view_start = self.cursor.saturating_sub(visible / 10);
        }
        let max_start = (self.session.end().max(self.cursor) + visible / 2)
            .saturating_sub(visible)
            .min(MAX_FRAMES);
        self.view_start = self.view_start.min(max_start);
        ui.add_enabled(
            max_start > 0,
            egui::Slider::new(&mut self.view_start, 0..=max_start)
                .show_value(false)
                .text("Timeline position"),
        )
        .on_hover_text("Scroll timeline horizontally");
        ui.add_space(3.0);

        let count = self.session.tracks.len();
        egui::ScrollArea::vertical()
            .scroll_source(
                egui::scroll_area::ScrollSource::SCROLL_BAR
                    | egui::scroll_area::ScrollSource::MOUSE_WHEEL,
            )
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let size = vec2(width, RULER + ROW * count.max(1) as f32);
                let (_, rect) = ui.allocate_space(size);
                let x = rect.left() + HEADER;
                let grid = Rect::from_min_max(pos2(x, rect.top()), rect.right_bottom());
                let ruler = Rect::from_min_size(grid.min, vec2(timeline_width, RULER));
                let lanes = Rect::from_min_max(ruler.left_bottom(), grid.max);
                let painter = ui.painter_at(grid);
                let pos = |frame: usize| x + (frame as f64 - self.view_start as f64) as f32 * scale;
                let frame = |point: f32| {
                    (self.view_start as f64 + f64::from((point - x) / scale))
                        .clamp(0.0, MAX_FRAMES as f64) as usize
                };
                let origin = self.view_start;
                let x_for_frame = |value: usize| x + (value as f64 - origin as f64) as f32 * scale;
                let frame_for_x = |point: f32| {
                    (origin as f64 + f64::from((point - x) / scale)).clamp(0.0, MAX_FRAMES as f64)
                        as usize
                };
                let cursor_x = pos(self.cursor);
                let grid_color = color(self.preferences.grid);
                painter.rect_filled(ruler, 5, PANEL);
                let beat = beat_frames(self.session.bpm);
                let step = if beat * f64::from(scale) < 10.0 { 4 } else { 1 };
                let stride = step as f64 * beat;
                let anchor = self.session.anchor as f64;
                let first = ((origin as f64 - anchor) / stride).ceil() as i64;
                let last =
                    ((origin.saturating_add(visible) as f64 - anchor) / stride).floor() as i64;
                for index in first..=last {
                    let bx = x + (anchor + index as f64 * stride - origin as f64) as f32 * scale;
                    let bar = index * step % 4 == 0;
                    painter.line_segment(
                        [pos2(bx, ruler.top()), pos2(bx, lanes.bottom())],
                        Stroke::new(
                            1.0_f32,
                            if bar {
                                grid_color
                            } else {
                                grid_color.gamma_multiply(0.58)
                            },
                        ),
                    );
                    if bar && stride * f64::from(scale) >= 16.0 {
                        painter.text(
                            pos2(bx + 5.0, ruler.center().y),
                            Align2::LEFT_CENTER,
                            if index < 0 {
                                "·".into()
                            } else {
                                (index * step / 4 + 1).to_string()
                            },
                            FontId::monospace(11.0),
                            MUTED,
                        );
                    }
                }

                let ruler_response =
                    ui.interact(ruler, ui.id().with("ruler"), Sense::click_and_drag());
                let seek = ruler_response
                    .interact_pointer_pos()
                    .filter(|_| ruler_response.clicked() || ruler_response.drag_stopped())
                    .map(|p| frame(p.x));
                let pending = self.pending.is_some();
                let mut selected = None;
                let mut edit = None;
                let mut dropped = None;
                let layout = egui::Layout::top_down(egui::Align::Min);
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
                    let track = &self.session.tracks[row];
                    let tint = color(track.color);
                    ui.painter().rect_filled(
                        header,
                        6,
                        if row == self.track {
                            PANEL.lerp_to_gamma(tint, 0.18)
                        } else {
                            PANEL
                        },
                    );
                    ui.painter().rect_filled(
                        Rect::from_min_size(header.min, vec2(4.0, header.height())),
                        2,
                        tint,
                    );
                    let mut header_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(("track", row))
                            .max_rect(header.shrink2(vec2(10.0, 7.0)))
                            .layout(layout),
                    );
                    let mut fields = (
                        track.name.clone(),
                        track.gain,
                        track.mute,
                        track.solo,
                        track.color,
                        track.waveform,
                    );
                    let mut changed = false;
                    header_ui.add_enabled_ui(!pending, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(row == self.track, format!("{:02}", row + 1))
                                .clicked()
                            {
                                selected = Some((row, None, None));
                            }
                            changed |= ui
                                .add(egui::TextEdit::singleline(&mut fields.0).desired_width(125.0))
                                .changed();
                        });
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(fields.2, "M")
                                .on_hover_text("Mute")
                                .clicked()
                            {
                                fields.2 = !fields.2;
                                changed = true;
                            }
                            if ui
                                .selectable_label(fields.3, "S")
                                .on_hover_text("Solo")
                                .clicked()
                            {
                                fields.3 = !fields.3;
                                changed = true;
                            }
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut fields.1)
                                        .range(0.0..=2.0)
                                        .speed(0.01)
                                        .fixed_decimals(2)
                                        .prefix("Gain "),
                                )
                                .changed();
                        });
                        ui.horizontal(|ui| {
                            changed |= ui
                                .color_edit_button_srgb(&mut fields.4)
                                .on_hover_text("Track and clip color")
                                .changed();
                            changed |= ui
                                .color_edit_button_srgb(&mut fields.5)
                                .on_hover_text("Waveform color")
                                .changed();
                            ui.label(RichText::new("Track / Wave").color(MUTED).small());
                        });
                    });
                    if changed {
                        edit = Some((row, fields));
                    }

                    painter.line_segment(
                        [lane.left_bottom(), lane.right_bottom()],
                        Stroke::new(1.0_f32, grid_color),
                    );
                    let lane_response =
                        ui.interact(lane, ui.id().with(("lane", row)), Sense::click());
                    if lane_response.clicked()
                        && let Some(p) = lane_response.interact_pointer_pos()
                    {
                        selected = Some((row, None, Some(frame_for_x(p.x))));
                    }

                    for (index, clip) in track.clips.iter().enumerate() {
                        let bounds = Rect::from_min_max(
                            pos2(x_for_frame(clip.start), y + 8.0),
                            pos2(
                                x_for_frame(clip.end()).max(x_for_frame(clip.start) + 4.0),
                                y + ROW - 8.0,
                            ),
                        );
                        let shown = bounds.intersect(lane);
                        if !shown.is_positive() {
                            continue;
                        }
                        let active = self.selected == Some((row, index));
                        painter.rect_filled(
                            shown,
                            5,
                            tint.gamma_multiply(if active { 0.48 } else { 0.31 }),
                        );
                        if let Some(file) = self.audio.get(&clip.path) {
                            let center = shown.center().y + 6.0;
                            let wave = color(track.waveform);
                            let mut pixel = shown.left().ceil();
                            let start = clip.offset;
                            let end = start + clip.length;
                            while pixel < shown.right() {
                                let a = (start + ((pixel - bounds.left()) / scale) as usize)
                                    .min(end - 1);
                                let b = (start + ((pixel + 2.0 - bounds.left()) / scale) as usize)
                                    .clamp(a + 1, end);
                                let height = (file.peak(a, b) * 28.0).max(0.5);
                                painter.line_segment(
                                    [pos2(pixel, center - height), pos2(pixel, center + height)],
                                    Stroke::new(1.0_f32, wave),
                                );
                                pixel += 2.0;
                            }
                        }
                        let label = painter.with_clip_rect(shown);
                        label.text(
                            shown.left_top() + vec2(7.0, 5.0),
                            Align2::LEFT_TOP,
                            name(&clip.path),
                            FontId::proportional(12.0),
                            TEXT,
                        );
                        painter.rect_stroke(
                            shown,
                            5,
                            Stroke::new(if active { 2.0_f32 } else { 1.0 }, tint),
                            StrokeKind::Inside,
                        );

                        let response = ui.interact(
                            shown,
                            ui.id().with(("clip", row, index)),
                            Sense::click_and_drag(),
                        );
                        if (response.clicked() || response.drag_started())
                            && let Some(p) = response.interact_pointer_pos()
                        {
                            selected = Some((
                                row,
                                Some(index),
                                response.clicked().then(|| frame_for_x(p.x)),
                            ));
                            if response.drag_started() && !pending {
                                let press_x = ui
                                    .input(|i| i.pointer.press_origin())
                                    .map_or(p.x, |press| press.x);
                                self.drag = Some((row, index, press_x));
                            }
                        }
                        if response.drag_stopped()
                            && let Some((source_row, source_index, press_x)) = self.drag.take()
                            && (source_row, source_index) == (row, index)
                            && let Some(p) = ui.input(|i| i.pointer.interact_pos())
                            && lanes.contains(p)
                        {
                            let target = ((p.y - lanes.top()) / ROW) as usize;
                            let delta = (p.x - press_x) / scale;
                            dropped = Some((
                                (row, index),
                                target.min(count - 1),
                                (clip.start as f32 + delta).max(0.0) as usize,
                            ));
                        }
                    }
                }
                if count == 0 {
                    painter.text(
                        lanes.center(),
                        Align2::CENTER_CENTER,
                        "Drop an audio file here or choose Import audio",
                        FontId::proportional(15.0),
                        MUTED,
                    );
                }
                if let Some((row, index, press_x)) = self.drag
                    && let Some(pointer) = ui.input(|i| i.pointer.interact_pos())
                    && lanes.contains(pointer)
                {
                    let clip = &self.session.tracks[row].clips[index];
                    let value = self
                        .snap((clip.start as f32 + (pointer.x - press_x) / scale).max(0.0) as usize)
                        .min(MAX_FRAMES - clip.length);
                    let top = lanes.top() + ((pointer.y - lanes.top()) / ROW).floor() * ROW;
                    let ghost = Rect::from_min_size(
                        pos2(x_for_frame(value), top + 8.0),
                        vec2(clip.length as f32 * scale, ROW - 16.0),
                    )
                    .intersect(lanes);
                    if ghost.is_positive() {
                        let tint = color(self.session.tracks[row].color);
                        painter.rect_filled(ghost, 5, tint.gamma_multiply(0.33));
                        painter.rect_stroke(
                            ghost,
                            5,
                            Stroke::new(2.0_f32, tint),
                            StrokeKind::Inside,
                        );
                    }
                }
                if (grid.left()..=grid.right()).contains(&cursor_x) {
                    let cursor = color(self.preferences.playhead);
                    painter.line_segment(
                        [pos2(cursor_x, grid.top()), pos2(cursor_x, grid.bottom())],
                        Stroke::new(1.5_f32, cursor),
                    );
                    painter.circle_filled(pos2(cursor_x, ruler.top() + 4.0), 3.5, cursor);
                }
                if let Some((row, clip, at)) = selected {
                    self.track = row;
                    self.selected = clip.map(|index| (row, index));
                    if let Some(at) = at {
                        self.seek(at);
                    }
                }
                if let Some(at) = seek {
                    self.seek(at);
                }
                if let Some((from, track, frame)) = dropped {
                    self.move_clip(from, track, frame);
                }
                if let Some((row, (name, gain, mute, solo, color, waveform))) = edit {
                    self.store_undo();
                    let track = &mut self.session.tracks[row];
                    let audio_changed = (track.gain, track.mute, track.solo) != (gain, mute, solo);
                    track.name = name;
                    track.gain = gain;
                    track.mute = mute;
                    track.solo = solo;
                    track.color = color;
                    track.waveform = waveform;
                    if audio_changed {
                        self.update_mix();
                    }
                }
            });
    }

    fn settings_panel(&mut self, ctx: &Context) {
        let mut open = self.settings;
        let mut changed = false;
        egui::Window::new("Settings").open(&mut open).default_width(420.0).show(ctx, |ui| {
            ui.heading("Appearance");
            egui::Grid::new("appearance").num_columns(2).show(ui, |ui| {
                for (label, value) in [
                    ("Accent", &mut self.preferences.accent), ("Timeline", &mut self.preferences.background),
                    ("Beat grid", &mut self.preferences.grid), ("Playhead", &mut self.preferences.playhead),
                ] {
                    ui.label(label);
                    changed |= ui.color_edit_button_srgb(value).changed();
                    ui.end_row();
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.heading("Keyboard shortcuts");
                if ui.button("Restore defaults").clicked() {
                    self.preferences.shortcuts = Preferences::default().shortcuts;
                    self.binding = None;
                    changed = true;
                }
            });
            ui.label(RichText::new("Click a binding and press a key combination. Reusing one moves it to the new action.").color(MUTED));
            egui::ScrollArea::vertical().max_height(388.0).show(ui, |ui| {
                egui::Grid::new("shortcuts").striped(true).min_col_width(105.0).show(ui, |ui| {
                    for action in Action::ALL {
                        ui.label(action.label());
                        let label = if self.binding == Some(action) { "Press keys…".into() } else {
                            self.preferences.shortcuts.get(&action).map_or_else(|| "Unassigned".into(), |b| b.display(ctx))
                        };
                        if ui.button(label).clicked() { self.binding = Some(action); }
                        if ui.small_button("Clear").clicked() {
                            self.preferences.shortcuts.remove(&action);
                            self.binding = None;
                            changed = true;
                        }
                        ui.end_row();
                    }
                });
            });
        });
        self.settings = open;
        if !open {
            self.binding = None;
        }
        if changed {
            self.persist_preferences();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Audio, Clip, Track};
    use std::{path::PathBuf, sync::Arc};

    #[test]
    fn drag_moves_clip_between_lanes_and_snaps_start() {
        let ctx = Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        let audio = PathBuf::from("kick.wav");
        let length = SAMPLE_RATE as usize * 2;
        studio
            .audio
            .insert(audio.clone(), Arc::new(Audio::new(vec![[0.3; 2]; length])));
        let mut track = Track::new("Kick".into(), 0);
        track.clips.push(Clip {
            path: audio,
            start: 0,
            offset: 0,
            length,
        });
        studio.session.tracks = vec![track, Track::new("Drums".into(), 1)];
        let mut frame = |events| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 620.0))),
                    events,
                    ..egui::RawInput::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| studio.arrangement(ui, &mut None));
                },
            );
        };
        let start = pos2(300.0, 140.0);
        let end = pos2(396.0, 240.0);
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
        assert!(studio.session.tracks[0].clips.is_empty());
        assert_eq!(
            studio.session.tracks[1].clips[0].start,
            SAMPLE_RATE as usize
        );
    }
}
