use crate::{
    app::{ClipDrag, ImportTarget, Studio, name},
    file_drop::FileDrop,
    preferences::{self, Action, Preferences, Theme, ZoomAnchor},
    session::MAX_FRAMES,
    tempo::{MAX_BPM, MIN_BPM, SAMPLE_RATE, beat_frames},
    theme::{Palette, color},
};
use eframe::egui::{
    self, Align2, Color32, Context, FontId, Frame, Rect, RichText, Sense, Stroke, StrokeKind, Ui,
    pos2, vec2,
};

const HEADER: f32 = 202.0;
const ROW: f32 = 100.0;
const RULER: f32 = 36.0;
#[derive(Clone, Copy)]
struct TimelineAxis {
    left: f32,
    start: usize,
    scale: f64,
}

impl TimelineAxis {
    fn x(self, frame: f64) -> f32 {
        self.left + ((frame - self.start as f64) * self.scale) as f32
    }

    fn frame(self, x: f32) -> f64 {
        (self.start as f64 + (f64::from(x) - f64::from(self.left)) / self.scale)
            .clamp(0.0, MAX_FRAMES as f64)
    }

    fn visible_samples(self, bounds: Rect, start: usize, length: usize) -> std::ops::Range<usize> {
        let first = (self.frame(bounds.left()).floor() as usize)
            .saturating_sub(1)
            .max(start);
        let last = (self.frame(bounds.right()).ceil() as usize + 1).min(start + length);
        first..last
    }
}

struct ClipAppearance {
    start: usize,
    selected: bool,
    audible: bool,
    moving: bool,
}

fn paint_timeline_grid(
    painter: &egui::Painter,
    axis: TimelineAxis,
    ruler: Rect,
    bottom: f32,
    session: &crate::session::Session,
    palette: &Palette,
) {
    let labels = painter.with_clip_rect(ruler);
    let first_frame = axis.frame(ruler.left());
    let last_frame = axis.frame(ruler.right());
    if axis.scale >= 1.0 {
        let tick = ((12.0 / axis.scale).ceil() as usize)
            .max(1)
            .next_power_of_two();
        let stride = tick * 8;
        let first = (first_frame.ceil() as usize).div_ceil(tick) * tick;
        for frame in (first..=last_frame.floor() as usize).step_by(tick) {
            let x = axis.x(frame as f64);
            let major = frame % stride == 0;
            painter.line_segment(
                [
                    pos2(x, ruler.bottom() - if major { 12.0 } else { 6.0 }),
                    pos2(x, bottom),
                ],
                Stroke::new(
                    1.0_f32,
                    if major {
                        palette.grid
                    } else {
                        palette.grid.gamma_multiply(0.35)
                    },
                ),
            );
            if major {
                labels.text(
                    pos2(x + 3.0, ruler.top() + 2.0),
                    Align2::LEFT_TOP,
                    format!("{frame} smp"),
                    FontId::monospace(10.0),
                    palette.muted,
                );
                labels.text(
                    pos2(x + 3.0, ruler.bottom() - 3.0),
                    Align2::LEFT_BOTTOM,
                    time(frame),
                    FontId::monospace(10.0),
                    palette.muted,
                );
            }
        }
        return;
    }
    let period = beat_frames(session.bpm);
    let anchor = session.anchor as f64;
    let beat_pixels = period * axis.scale;
    let parts = [16_i64, 8, 4, 2, 1]
        .into_iter()
        .find(|parts| beat_pixels / (*parts as f64) >= 13.0)
        .unwrap_or(1);
    let step = if beat_pixels < 12.0 {
        ((12.0 / (beat_pixels * 4.0)).ceil() as i64).max(1) * 4
    } else {
        1
    };
    let stride = period * step as f64 / parts as f64;
    let first = ((first_frame - anchor) / stride).ceil() as i64;
    let last = ((last_frame - anchor) / stride).floor() as i64;
    for index in first..=last {
        let frame = anchor + index as f64 * stride;
        let x = axis.x(frame);
        let beat = index * step % parts == 0;
        let bar = index * step % (parts * 4) == 0;
        painter.line_segment(
            [
                pos2(
                    x,
                    if bar {
                        ruler.top()
                    } else {
                        ruler.bottom() - if beat { 12.0 } else { 6.0 }
                    },
                ),
                pos2(x, bottom),
            ],
            Stroke::new(
                1.0_f32,
                if bar {
                    palette.grid
                } else {
                    palette.grid.gamma_multiply(if beat { 0.62 } else { 0.32 })
                },
            ),
        );
        if bar {
            let bar_number = index * step / (parts * 4) + 1;
            labels.text(
                pos2(x + 4.0, ruler.top() + 3.0),
                Align2::LEFT_TOP,
                if index < 0 {
                    "·".into()
                } else {
                    bar_number.to_string()
                },
                FontId::monospace(11.0),
                palette.muted,
            );
            if beat_pixels * 4.0 >= 55.0 {
                labels.text(
                    pos2(x + 4.0, ruler.bottom() - 3.0),
                    Align2::LEFT_BOTTOM,
                    time(frame.max(0.0).round() as usize),
                    FontId::monospace(10.0),
                    palette.muted,
                );
            }
        }
    }
}

fn choice(ui: &mut Ui, label: &str, action: Action, command: &mut Option<Action>) {
    if ui.button(label).clicked() {
        *command = Some(action);
        ui.close();
    }
}

enum TransportIcon {
    Play,
    Pause,
    Stop,
}

fn transport_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: TransportIcon,
    hint: &str,
) -> egui::Response {
    let response = ui
        .add_sized([34.0, 29.0], egui::Button::new(""))
        .on_hover_text(hint);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), hint));
    let at = response.rect.center();
    let painter = ui.painter();
    match icon {
        TransportIcon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at + vec2(-4.0, -6.0),
                    at + vec2(6.0, 0.0),
                    at + vec2(-4.0, 6.0),
                ],
                palette.accent,
                Stroke::NONE,
            ));
        }
        TransportIcon::Pause => {
            for x in [-4.5, 1.5] {
                painter.rect_filled(
                    Rect::from_min_size(at + vec2(x, -6.0), vec2(3.0, 12.0)),
                    1,
                    palette.text,
                );
            }
        }
        TransportIcon::Stop => {
            painter.rect_filled(
                Rect::from_center_size(at, vec2(11.0, 11.0)),
                1,
                palette.text,
            );
        }
    }
    response
}

fn time(frame: usize) -> String {
    let ms = frame as u64 * 1000 / u64::from(SAMPLE_RATE);
    format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll();
        if self.playing || self.beat_playing || self.pending.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_discard() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let dropped = if self.beat_mode {
            None
        } else {
            FileDrop::read(ctx)
        };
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

        let palette = Palette::new(&self.preferences);
        if ctx.style().visuals.dark_mode != palette.dark {
            let frame_theme = if palette.dark {
                egui::SystemTheme::Dark
            } else {
                egui::SystemTheme::Light
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(frame_theme));
        }
        ctx.set_visuals(palette.visuals());

        self.command_bars(ctx, &palette, &mut command);

        egui::TopBottomPanel::bottom("status")
            .frame(
                Frame::new()
                    .fill(palette.panel)
                    .inner_margin(egui::Margin::symmetric(14, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((from, to)) = self.range.filter(|_| !self.beat_mode) {
                        ui.label(
                            RichText::new(format!(
                                "Selection  {} – {}  ·  {}",
                                time(from),
                                time(to),
                                time(to - from)
                            ))
                            .monospace(),
                        );
                        ui.separator();
                    }
                    if !self.beat_mode && self.group.len() > 1 {
                        ui.label(format!("{} clips selected", self.group.len()));
                        ui.separator();
                    }
                    if !self.beat_mode
                        && self.range.is_none()
                        && let Some(id) = self.selected
                    {
                        ui.label(
                            RichText::new(format!("Clip start  {}", time(self.clip(id).start)))
                                .monospace(),
                        );
                        ui.separator();
                    }
                    if self.pending.is_some() {
                        ui.spinner();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                                .monospace()
                                .color(palette.muted),
                        );
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(&self.status).color(palette.muted))
                                    .truncate(),
                            )
                            .on_hover_text(&self.status);
                        });
                    });
                });
            });

        egui::SidePanel::right("library")
            .exact_width(232.0)
            .frame(
                Frame::new()
                    .fill(palette.panel)
                    .inner_margin(egui::Margin::same(13)),
            )
            .show(ctx, |ui| self.library(ui, &mut command));

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.canvas)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| {
                if self.beat_mode {
                    self.beat_maker(ui, &mut command);
                } else {
                    self.arrangement(ui, &mut command, dropped);
                }
            });

        if self.settings {
            self.settings_panel(ctx);
        }
        if let Some(action) = command {
            self.run(ctx, action);
        }
    }
}

impl Studio {
    fn command_bars(&mut self, ctx: &Context, palette: &Palette, command: &mut Option<Action>) {
        let accent = palette.accent;
        egui::TopBottomPanel::top("project_menu")
            .frame(
                Frame::new()
                    .fill(palette.chrome)
                    .inner_margin(egui::Margin::symmetric(12, 4))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(logo) = &self.logo {
                        ui.image((logo.id(), vec2(22.0, 22.0)));
                    }
                    ui.strong("WaveRust");
                    ui.separator();
                    let menus: &[(&str, &[Action])] = &[
                        (
                            "File",
                            &[
                                Action::New,
                                Action::Open,
                                Action::Import,
                                Action::Save,
                                Action::SaveAs,
                                Action::Export,
                            ],
                        ),
                        (
                            "Edit",
                            &[
                                Action::Undo,
                                Action::Redo,
                                Action::Cut,
                                Action::Copy,
                                Action::Paste,
                                Action::Duplicate,
                                Action::Delete,
                            ],
                        ),
                        (
                            "Select",
                            &[Action::ClearRange, Action::Crop, Action::RippleDelete],
                        ),
                        (
                            "View",
                            &[
                                Action::ZoomIn,
                                Action::ZoomOut,
                                Action::Mode,
                                Action::Settings,
                            ],
                        ),
                        ("Transport", &[Action::Play, Action::Stop]),
                        (
                            "Tracks",
                            &[Action::AddTrack, Action::RemoveTrack, Action::Library],
                        ),
                        (
                            "Tools",
                            &[
                                Action::RangeTool,
                                Action::Split,
                                Action::TrimStart,
                                Action::TrimEnd,
                                Action::Snap,
                            ],
                        ),
                        ("Analyze", &[Action::Analyze, Action::SetBeat]),
                    ];
                    ui.scope(|ui| {
                        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                        for &(label, actions) in menus {
                            ui.menu_button(label, |ui| {
                                for &action in actions {
                                    choice(ui, action.label(), action, command);
                                }
                            });
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.dirty {
                            ui.label(RichText::new("•").color(accent));
                        }
                        let title = self
                            .path
                            .as_deref()
                            .map_or_else(|| "Untitled project".into(), name);
                        ui.add(
                            egui::Label::new(RichText::new(&title).color(palette.muted)).truncate(),
                        )
                        .on_hover_text(title);
                    });
                });
            });
        egui::TopBottomPanel::top("editor_tools")
            .frame(Frame::new().fill(palette.panel).inner_margin(egui::Margin::symmetric(12, 9)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.scope(|ui| {
                        let editor = ui.selectable_label(!self.beat_mode, "Editor");
                        let beat = ui.selectable_label(self.beat_mode, "Beat Maker");
                        if (editor.clicked() && self.beat_mode) || (beat.clicked() && !self.beat_mode) {
                            *command = Some(Action::Mode);
                        }
                    });
                    ui.separator();
                    let running = self.playing || self.beat_playing;
                    let play_tool = if running { TransportIcon::Pause } else { TransportIcon::Play };
                    let play_hint = if running { "Pause" } else if self.beat_mode { "Loop pattern" } else { "Play" };
                    if transport_button(ui, palette, play_tool, play_hint).clicked() {
                        *command = Some(Action::Play);
                    }
                    if transport_button(ui, palette, TransportIcon::Stop, "Stop / Return to start").clicked() {
                        *command = Some(Action::Stop);
                    }
                    let position = if self.beat_mode {
                        let steps = self.session.pattern.bars * crate::beat::STEPS_PER_BAR;
                        let at = (self.beat_position as f64 / (beat_frames(self.session.bpm) / 4.0)).floor() as usize % steps;
                        format!("{}.{}", at / 16 + 1, at % 16 + 1)
                    } else { time(self.cursor) };
                    ui.add_sized([104.0, 28.0], egui::Label::new(RichText::new(position).monospace().size(15.0).color(palette.text)));
                    ui.separator();
                    let mut bpm = self.session.bpm;
                    if ui.add_enabled(self.pending.is_none(), egui::DragValue::new(&mut bpm)
                        .speed(0.01).range(MIN_BPM..=MAX_BPM).fixed_decimals(2).suffix(" BPM"))
                        .on_hover_text("Project tempo · click to enter an exact BPM").changed()
                    {
                        self.store_undo();
                        self.session.bpm = bpm;
                        self.restart_beat();
                    }
                    if !self.beat_mode && ui.add_enabled(self.session.end() > 0 && self.pending.is_none(),
                        egui::Button::new("Detect tempo")).clicked() {
                        *command = Some(Action::Analyze);
                    }
                    if ui.selectable_label(self.preferences.snap, "Snap")
                        .on_hover_text("Snap moves to beats, clip edges or the playhead. Hold Alt to move freely.").clicked()
                    {
                        *command = Some(Action::Snap);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Settings").clicked() { *command = Some(Action::Settings); }
                        if ui.button("Export WAV").clicked() { *command = Some(Action::Export); }
                        if ui.add(egui::Button::new(RichText::new("Import audio").color(palette.on_accent()).strong()).fill(accent)).clicked() {
                            *command = Some(Action::Import);
                        }
                    });
                });
            });
    }

    fn library(&mut self, ui: &mut Ui, command: &mut Option<Action>) {
        let palette = Palette::new(&self.preferences);
        ui.heading("Sample library");
        ui.add_space(8.0);
        if ui.button("Choose folder…").clicked() {
            *command = Some(Action::Library);
        }
        if let Some(folder) = &self.preferences.folder {
            ui.add(egui::Label::new(RichText::new(name(folder)).color(palette.muted)).truncate())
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
                    egui::Button::new(if self.beat_mode {
                        "Add to pattern"
                    } else {
                        "Insert at playhead"
                    }),
                )
                .clicked()
            {
                *command = Some(if self.beat_mode {
                    Action::BeatSample
                } else {
                    Action::Insert
                });
            }
        });
        ui.separator();
        if self.samples.is_empty() {
            ui.label(
                RichText::new("Choose a local folder with kicks, loops or other audio.")
                    .color(palette.muted),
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
                    *command = Some(if self.beat_mode {
                        Action::BeatSample
                    } else {
                        Action::Insert
                    });
                }
            }
        });
    }

    fn arrangement(
        &mut self,
        ui: &mut Ui,
        command: &mut Option<Action>,
        file_drop: Option<FileDrop>,
    ) {
        let palette = Palette::new(&self.preferences);
        ui.horizontal(|ui| {
            if ui.button("+ Track").clicked() {
                *command = Some(Action::AddTrack);
            }
            ui.separator();
            let move_tool = ui.selectable_label(!self.range_tool, "Move")
                .on_hover_text("Shift-click to group · Alt-drag for free placement · ←/→ nudge 1 ms · Shift + ←/→ nudge 10 ms");
            let select_tool = ui.selectable_label(self.range_tool, "Select");
            if (move_tool.clicked() && self.range_tool)
                || (select_tool.clicked() && !self.range_tool)
            {
                *command = Some(Action::RangeTool);
            }
            ui.separator();
            for (label, action, hint) in [
                ("Cut", Action::Cut, "Click a clip or drag a time range"),
                ("Copy", Action::Copy, "Click a clip or drag a time range"),
                ("Paste", Action::Paste, "Copy or cut audio first"),
                ("Split", Action::Split, "Place the playhead inside a clip"),
                ("Keep range", Action::Crop, "Drag a time range that contains audio"),
                ("Ripple delete", Action::RippleDelete, "Drag a time range to delete"),
            ] {
                if ui.add_enabled(self.can_edit(action), egui::Button::new(label))
                    .on_disabled_hover_text(hint)
                    .on_hover_text(action.label())
                    .clicked()
                {
                    *command = Some(action);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Fit").on_hover_text("Fit selection or project").clicked() {
                    *command = Some(Action::ZoomFit);
                }
                if ui.button("+").on_hover_text("Zoom in").clicked() {
                    *command = Some(Action::ZoomIn);
                }
                if ui.button("−").on_hover_text("Zoom out").clicked() {
                    *command = Some(Action::ZoomOut);
                }
                ui.label(RichText::new("Zoom").color(palette.muted));
            });
        });
        let width = ui.available_width();
        let timeline_width = (width - HEADER).max(1.0);
        self.timeline_width = timeline_width;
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
                self.follow_playhead = false;
                self.zoom_timeline(factor, Some(pointer.x - viewport.left() - HEADER));
                pan = horizontal;
            }
        }
        let scale = self.zoom / SAMPLE_RATE as f32;
        let visible = (timeline_width / scale) as usize;
        let was_visible =
            self.cursor >= self.view_start && self.cursor <= self.view_start + visible;
        if self.playing && self.follow_playhead && !was_visible {
            self.view_start = self.cursor.saturating_sub(visible / 10);
        }
        let max_start = self
            .session
            .end()
            .max(self.cursor)
            .max(visible)
            .max(self.view_start)
            .min(MAX_FRAMES.saturating_sub(visible));
        let max_start = if self.drag.is_some() {
            max_start
                .max(self.view_start.saturating_add(visible / 2))
                .min(MAX_FRAMES.saturating_sub(visible))
        } else {
            max_start
        };
        self.view_start = (self.view_start as f64 - f64::from(pan / scale))
            .round()
            .clamp(0.0, max_start as f64) as usize;
        if self.drag.is_some()
            && let Some(p) = ui.input(|i| i.pointer.interact_pos())
        {
            let rect = ui.max_rect();
            let left = rect.left() + HEADER;
            let right = rect.right();
            let amount = (visible / 55).max(1);
            if p.x >= right - 28.0 && p.x <= right {
                self.view_start = (self.view_start + amount).min(max_start);
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            } else if p.x <= left + 28.0 && p.x >= left {
                self.view_start = self.view_start.saturating_sub(amount);
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
        }
        egui::TopBottomPanel::bottom("timeline_scroll")
            .frame(
                Frame::new()
                    .fill(palette.panel)
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show_inside(ui, |ui| {
                ui.spacing_mut().slider_width = ui.available_width() - 8.0;
                let response = ui
                    .add_enabled(
                        max_start > 0,
                        egui::Slider::new(&mut self.view_start, 0..=max_start).show_value(false),
                    )
                    .on_hover_text("Timeline position · Shift + scroll to pan");
                if response.changed() {
                    self.follow_playhead = false;
                }
            });
        ui.add_space(4.0);

        let count = self.session.tracks.len();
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
                let lanes = Rect::from_min_size(ruler.left_bottom(), vec2(timeline_width, ROW * count.max(1) as f32));
                let drop_zone = Rect::from_min_max(ruler.left_bottom(), grid.max).intersect(ui.clip_rect());
                let painter = ui.painter_at(grid);
                let axis = TimelineAxis { left: x, start: self.view_start, scale: f64::from(self.zoom) / f64::from(SAMPLE_RATE) };
                let x_for_frame = |frame: usize| axis.x(frame as f64);
                let frame_for_x = |x: f32| axis.frame(x).round() as usize;
                let cursor_x = x_for_frame(self.cursor);
                let grid_color = palette.grid;
                painter.rect_filled(ruler, 3, palette.panel);
                ui.painter().text(
                    pos2(rect.left() + 8.0, ruler.center().y),
                    Align2::LEFT_CENTER,
                    "Tracks",
                    FontId::proportional(13.0),
                    palette.text,
                );
                paint_timeline_grid(&painter, axis, ruler, lanes.bottom(), &self.session, &palette);

                let ruler_response = ui
                    .interact(ruler, ui.id().with("ruler"), Sense::click_and_drag())
                    .on_hover_text(
                        "Click to seek. Drag to select a time range on the active track.",
                    );
                if ruler_response.drag_started()
                    && let Some(press) = ui.input(|i| i.pointer.press_origin())
                {
                    self.range_start = Some(frame_for_x(press.x));
                }
                let mut drag_range = if ruler_response.dragged() || ruler_response.drag_stopped() {
                    self.range_start
                        .zip(ui.input(|i| i.pointer.interact_pos()).map(|p| frame_for_x(p.x)))
                } else {
                    None
                };
                let seek = ruler_response
                    .interact_pointer_pos()
                    .filter(|_| ruler_response.clicked())
                    .map(|p| frame_for_x(p.x));
                let mut finish_range = ruler_response.drag_stopped();
                let pending = self.pending.is_some();
                let mut selected = None;
                let mut edit = None;
                let mut clip_press = None;
                let extend = ui.input(|i| i.modifiers.shift);
                let free = ui.input(|i| i.modifiers.alt);
                let released = ui.input(|i| i.pointer.any_released());
                let pointer = ui.input(|i| i.pointer.interact_pos());
                let mut range_row = None;
                let layout = egui::Layout::top_down(egui::Align::Min);
                let solo_active = self.session.solo_active();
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
                    let audible = track.is_audible(solo_active);
                    let tint = if audible { color(track.color) } else { palette.inactive_track() };
                    if !audible { painter.rect_filled(lane, 0, palette.inactive_track().gamma_multiply(0.18)); }
                    ui.painter().rect_filled(
                        header,
                        6,
                        if row == self.track {
                            palette.panel.lerp_to_gamma(tint, 0.18)
                        } else if !audible {
                            palette.canvas.lerp_to_gamma(palette.inactive_track(), 0.25)
                        } else {
                            palette.panel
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
                                .selectable_label(
                                    row == self.track || self.group.iter().any(|id| id.0 == row),
                                    format!("{:02}", row + 1),
                                )
                                .on_hover_text("Select all clips on this track · Shift-click to add or remove a track")
                                .clicked()
                            {
                                selected = Some((row, None, None));
                            }
                            changed |= ui
                                .add(egui::TextEdit::singleline(&mut fields.0).desired_width(102.0))
                                .changed();
                            if ui
                                .add_enabled(!pending, egui::Button::new("×").small())
                                .on_hover_text("Remove track")
                                .clicked()
                            {
                                remove_track = Some(row);
                            }
                        });
                        ui.horizontal(|ui| {
                            let mute_color = Color32::from_rgb(174, 45, 50);
                            let mute_button = if fields.2 {
                                egui::Button::new(RichText::new("M").color(Color32::WHITE))
                                    .fill(mute_color).stroke(Stroke::new(1.0_f32, mute_color))
                            } else { egui::Button::new("M") };
                            if ui.add(mute_button)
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
                            ui.label(RichText::new("Track / Wave").color(palette.muted).small());
                        });
                    });
                    if changed {
                        edit = Some((row, fields));
                    }

                    painter.line_segment(
                        [lane.left_bottom(), lane.right_bottom()],
                        Stroke::new(1.0_f32, grid_color),
                    );
                    let lane_response = ui.interact(
                        lane,
                        ui.id().with(("lane", row)),
                        if self.range_tool {
                            Sense::click_and_drag()
                        } else {
                            Sense::click()
                        },
                    );
                    if lane_response.clicked()
                        && let Some(p) = lane_response.interact_pointer_pos()
                    {
                        let frame = frame_for_x(p.x);
                        let clip = self.clip_at(row, frame).map(|(_, index)| index);
                        selected = Some((row, clip, Some(frame)));
                    }
                    if self.range_tool {
                        if lane_response.drag_started()
                            && let Some(press) = ui.input(|i| i.pointer.press_origin())
                        {
                            self.range_start = Some(frame_for_x(press.x));
                            range_row = Some(row);
                        }
                        if lane_response.dragged() || lane_response.drag_stopped() {
                            range_row = Some(row);
                            drag_range = self.range_start.zip(
                                ui.input(|i| i.pointer.interact_pos())
                                    .map(|p| frame_for_x(p.x)),
                            );
                            finish_range |= lane_response.drag_stopped();
                        }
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
                        let active = self.selected == Some((row, index))
                            || self.group.contains(&(row, index));
                        self.paint_clip(&painter, bounds.intersect(lane), axis, (row, index), &palette,
                            ClipAppearance { start: clip.start, selected: active, audible, moving: false });

                        if self.range_tool {
                            continue;
                        }
                        let response = ui.interact(
                            shown,
                            ui.id().with(("clip", row, index)),
                            Sense::click_and_drag(),
                        );
                        let response = response.on_hover_text(
                            "Drag to move · Shift-click to group · Alt-drag for free placement",
                        );
                        if response.clicked()
                            && let Some(p) = response.interact_pointer_pos()
                        {
                            selected =
                                Some((row, Some(index), (!extend).then(|| frame_for_x(p.x))));
                        }
                        if response.drag_started()
                            && !pending
                            && let Some(press) = ui.input(|i| i.pointer.press_origin())
                        {
                            clip_press = Some(ClipDrag {
                                anchor: (row, index),
                                press_frame: frame_for_x(press.x),
                            });
                        }
                    }
                }
                let new_track_top = ruler.bottom() + count as f32 * ROW;
                let new_track = Rect::from_min_size(pos2(x, new_track_top), vec2(timeline_width, ROW))
                    .intersect(drop_zone);
                if new_track.is_positive() {
                    painter.rect_stroke(new_track.shrink(5.0), 5, Stroke::new(1.0_f32, grid_color), StrokeKind::Inside);
                    painter.text(new_track.center(), Align2::CENTER_CENTER, "Drop audio to create a track",
                        FontId::proportional(14.0), palette.muted);
                }
                if let Some(position) = file_drop.as_ref().and_then(|drop| drop.position)
                    && drop_zone.contains(position)
                    && ui.ctx().layer_id_at(position).is_none_or(|layer| layer == ui.layer_id())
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
                        painter.rect_filled(bounds, 5, accent.gamma_multiply(0.13));
                        let guide_x = x_for_frame(frame);
                        painter.line_segment([pos2(guide_x, drop_zone.top()), pos2(guide_x, bounds.bottom())],
                            Stroke::new(2.0_f32, accent));
                        painter.text(position + vec2(10.0, -9.0), Align2::LEFT_BOTTOM,
                            format!("{} · {}", if row < count { "Insert audio" } else { "New track" }, time(frame)),
                            FontId::monospace(13.0), palette.text);
                    }
                }
                if let Some(drag) = clip_press {
                    if self.selected != Some(drag.anchor) && !self.group.contains(&drag.anchor) {
                        self.pick_clips(drag.anchor.0, Some(drag.anchor.1), false);
                    }
                    self.range = None;
                    self.drag = Some(drag);
                }
                let destination = self
                    .drag
                    .as_ref()
                    .zip(pointer)
                    .filter(|(_, p)| lanes.contains(*p))
                    .map(|(drag, p)| {
                        let target = ((p.y - lanes.top()) / ROW) as usize;
                        let movement = self.plan_clip_move(
                            drag.anchor,
                            target.min(count - 1) as isize - drag.anchor.0 as isize,
                            frame_for_x(p.x) as isize - drag.press_frame as isize,
                            (self.preferences.snap && !free).then_some((8.0 / scale) as usize),
                        );
                        (drag.anchor, movement)
                    });
                if let Some((anchor, movement)) = destination {
                    let ids = self.moving_clips();
                    for id in ids {
                        let clip = self.clip(id);
                        let start = (clip.start as isize + movement.frames) as usize;
                        let row = (id.0 as isize + movement.rows) as usize;
                        let top = lanes.top() + row as f32 * ROW;
                        let left = x_for_frame(start);
                        let bounds = Rect::from_min_size(
                            pos2(left, top + 8.0),
                            vec2((clip.length as f32 * scale).max(4.0), ROW - 16.0),
                        );
                        self.paint_clip(&painter, bounds.intersect(lanes), axis, id, &palette,
                            ClipAppearance { start, selected: true, audible: self.session.tracks[row].is_audible(solo_active), moving: true });
                    }
                    if let Some(guide) = movement.guide {
                        let x = x_for_frame(guide);
                        painter.line_segment(
                            [pos2(x, ruler.top()), pos2(x, lanes.bottom())],
                            Stroke::new(1.5_f32, palette.accent),
                        );
                    }
                    if let Some(p) = pointer {
                        let start = (self.clip(anchor).start as isize + movement.frames) as usize;
                        painter.text(
                            p + vec2(10.0, -13.0),
                            Align2::LEFT_BOTTOM,
                            time(start),
                            FontId::monospace(13.0),
                            palette.text,
                        );
                    }
                }
                if let Some((a, b)) = drag_range.or(self.range) {
                    let left = x_for_frame(a.min(b));
                    let right = x_for_frame(a.max(b));
                    let shade = palette.accent.gamma_multiply(0.25);
                    let top = lanes.top() + range_row.unwrap_or(self.track) as f32 * ROW;
                    for (y, bottom) in [
                        (ruler.top(), ruler.bottom()),
                        (top, (top + ROW).min(lanes.bottom())),
                    ] {
                        let selection =
                            Rect::from_min_max(pos2(left, y), pos2(right, bottom)).intersect(grid);
                        if selection.is_positive() {
                            painter.rect_filled(selection, 0, shade);
                            painter.rect_stroke(
                                selection,
                                0,
                                Stroke::new(1.0_f32, palette.accent),
                                StrokeKind::Inside,
                            );
                        }
                    }
                }
                if (grid.left()..=grid.right()).contains(&cursor_x) {
                    let cursor = palette.playhead;
                    painter.line_segment(
                        [pos2(cursor_x, grid.top()), pos2(cursor_x, grid.bottom())],
                        Stroke::new(1.5_f32, cursor),
                    );
                    painter.circle_filled(pos2(cursor_x, ruler.top() + 4.0), 3.5, cursor);
                }
                if let Some((row, clip, at)) = selected {
                    if clip.is_none() && at.is_none() {
                        if !extend { self.pick_clips(row, None, false); }
                        self.pick_clips(row, None, true);
                    } else {
                        self.pick_clips(row, clip, extend);
                    }
                    if let Some(at) = at {
                        self.seek(at);
                    }
                }
                if let Some(at) = seek {
                    self.range = None;
                    self.seek(at);
                }
                if let Some(row) = range_row {
                    self.track = row;
                    self.selected = None;
                    self.group.clear();
                }
                if finish_range {
                    self.range_start = None;
                    if let Some((from, to)) = drag_range {
                        self.select_range(from, to);
                    }
                }
                if released {
                    self.drag = None;
                    if let Some((anchor, movement)) = destination {
                        self.apply_clip_move(anchor, movement);
                    }
                } else if !ui.input(|i| i.pointer.primary_down()) {
                    self.drag = None;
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
                if let Some(row) = remove_track
                    && row < self.session.tracks.len()
                {
                    self.store_undo();
                    self.session.tracks.remove(row);
                    self.track = self.track.min(self.session.tracks.len().saturating_sub(1));
                    self.selected = None;
                    self.group.clear();
                    self.range = None;
                    self.update_mix();
                }
            });
        if let Some(drop) = file_drop
            && !drop.paths.is_empty()
        {
            if let Some(target) = import_target {
                self.import(ui.ctx(), drop.paths, target);
            } else {
                self.status = if self.pending.is_some() {
                    "Finish the current task before dropping audio".into()
                } else {
                    "Drop audio on a track or below the tracks".into()
                };
            }
        }
    }

    fn paint_clip(
        &self,
        painter: &egui::Painter,
        shown: Rect,
        axis: TimelineAxis,
        id: (usize, usize),
        palette: &Palette,
        appearance: ClipAppearance,
    ) {
        if !shown.is_positive() {
            return;
        }
        let ClipAppearance {
            start,
            selected,
            audible,
            moving,
        } = appearance;
        let track = &self.session.tracks[id.0];
        let tint = if audible {
            color(track.color)
        } else {
            palette.border
        };
        let clip = self.clip(id);
        let fill = if !audible {
            palette
                .canvas
                .lerp_to_gamma(palette.border, if selected { 0.42 } else { 0.30 })
        } else if moving {
            palette.panel.lerp_to_gamma(tint, 0.35)
        } else {
            tint.gamma_multiply(if selected { 0.48 } else { 0.31 })
        };
        painter.rect_filled(shown, 5, fill);
        if let Some(file) = self.audio.get(&clip.path) {
            let wave = if !audible {
                palette.inactive_track()
            } else if palette.dark && track.waveform == [30, 65, 110] {
                tint.lerp_to_gamma(palette.text, 0.62)
            } else {
                color(track.waveform)
            };
            let wave_painter = painter.with_clip_rect(shown);
            if axis.scale >= 1.0 {
                let samples = axis.visible_samples(shown, start, clip.length);
                for (channel, height_fraction) in [0.25, 0.75].into_iter().enumerate() {
                    let y = shown.top() + 18.0 + height_fraction * (shown.height() - 18.0);
                    let amplitude = (shown.height() - 18.0) / 4.0 - 2.0;
                    wave_painter.line_segment(
                        [pos2(shown.left(), y), pos2(shown.right(), y)],
                        Stroke::new(1.0_f32, wave.gamma_multiply(0.27)),
                    );
                    let points: Vec<_> = samples
                        .clone()
                        .map(|frame| {
                            let value = file.frames[clip.offset + frame - start][channel];
                            pos2(axis.x(frame as f64), y - value * amplitude)
                        })
                        .collect();
                    if axis.scale >= 3.0 || points.len() == 1 {
                        for &point in &points {
                            wave_painter.circle_filled(point, 1.6, wave);
                        }
                    }
                    if points.len() > 1 {
                        wave_painter.add(egui::Shape::line(points, Stroke::new(1.0_f32, wave)));
                    }
                }
            } else {
                let center = shown.center().y + 6.0;
                let mut pixel = shown.left().ceil();
                let end = start + clip.length;
                while pixel < shown.right() {
                    let a = (axis.frame(pixel).floor() as usize).clamp(start, end - 1);
                    let b = (axis.frame(pixel + 1.0).ceil() as usize).clamp(a + 1, end);
                    let height = (file.peak(clip.offset + a - start, clip.offset + b - start)
                        * 28.0)
                        .max(0.5);
                    wave_painter.line_segment(
                        [pos2(pixel, center - height), pos2(pixel, center + height)],
                        Stroke::new(1.0_f32, wave),
                    );
                    pixel += 1.0;
                }
            }
        }
        if shown.width() >= 34.0 {
            painter.with_clip_rect(shown.shrink(2.0)).text(
                shown.left_top() + vec2(7.0, 5.0),
                Align2::LEFT_TOP,
                name(&clip.path),
                FontId::proportional(12.0),
                if audible { palette.text } else { palette.muted },
            );
        }
        painter.rect_stroke(
            shown,
            5,
            Stroke::new(if selected { 2.0_f32 } else { 1.0 }, tint),
            StrokeKind::Inside,
        );
    }

    fn settings_panel(&mut self, ctx: &Context) {
        let palette = Palette::new(&self.preferences);
        let mut open = self.settings;
        let mut changed = false;
        egui::Window::new("Settings").open(&mut open).default_width(420.0).show(ctx, |ui| {
            ui.heading("Timeline");
            ui.horizontal(|ui| {
                ui.label("Zoom around");
                changed |= ui.radio_value(&mut self.preferences.zoom_anchor, ZoomAnchor::Playhead, "Playhead").changed();
                changed |= ui.radio_value(&mut self.preferences.zoom_anchor, ZoomAnchor::Pointer, "Mouse pointer").changed();
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.heading("Appearance");
                if ui.small_button("Reset colors").clicked() {
                    *self.preferences.colors_mut() = self.preferences.theme.colors();
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Theme");
                changed |= ui.selectable_value(&mut self.preferences.theme, Theme::Light, "Light").changed();
                changed |= ui.selectable_value(&mut self.preferences.theme, Theme::Dark, "Dark").changed();
            });
            egui::Grid::new("appearance").num_columns(2).show(ui, |ui| {
                let colors = self.preferences.colors_mut();
                for (label, value) in [
                    ("Accent", &mut colors.accent), ("Timeline", &mut colors.background),
                    ("Beat grid", &mut colors.grid), ("Playhead", &mut colors.playhead),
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
            ui.label(RichText::new("Click a binding and press a key combination. Reusing one moves it to the new action.").color(palette.muted));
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
        studio.session.tracks = vec![Track::new("One".into(), 0), Track::new("Two".into(), 1)];
        studio.range_tool = true;
        drag(&ctx, &mut studio, pos2(300.0, 240.0), pos2(396.0, 240.0));
        assert_eq!(studio.track, 1);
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
                        .show(ctx, |ui| studio.arrangement(ui, &mut None, None));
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
                        .show(ctx, |ui| studio.arrangement(ui, &mut None, None));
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
        studio.run(&ctx, Action::ZoomIn);
        let after = (studio.cursor - studio.view_start) as f64 * f64::from(studio.zoom)
            / f64::from(SAMPLE_RATE);
        assert!((after - f64::from(studio.timeline_width) / 2.0).abs() <= 0.01);
    }
    #[test]
    fn file_drop_imports_at_the_exact_position_in_a_lane_or_new_track() -> crate::audio::Result<()>
    {
        use crate::session::{Library, Mix, Session};
        let ctx = Context::default();
        let mut studio = Studio::with_preferences(Preferences::default());
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("drop.wav");
        let length = 4800;
        let audio = Library::from([(path.clone(), Arc::new(Audio::new(vec![[0.25; 2]; length])))]);
        let mut fixture = Track::new("Fixture".into(), 0);
        fixture.clips.push(Clip {
            path: path.clone(),
            start: 0,
            offset: 0,
            length,
        });
        let mix = Mix::new(
            &Session {
                tracks: vec![fixture],
                ..Session::default()
            },
            &audio,
        );
        crate::audio::export(&path, &mix)?;
        studio
            .session
            .tracks
            .push(Track::new("Existing track".into(), 0));

        let render = |studio: &mut Studio, drop: Option<FileDrop>| {
            let mut drop = drop;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 620.0))),
                    ..egui::RawInput::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        studio.arrangement(ui, &mut None, drop.take());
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
        let mut studio = Studio::with_preferences(Preferences::default());
        let path = PathBuf::from("no-beat.wav");
        let length = 2 * SAMPLE_RATE as usize;
        studio
            .audio
            .insert(path.clone(), Arc::new(Audio::new(vec![[0.0; 2]; length])));
        let mut track = Track::new("No beat".into(), 0);
        track.clips.push(Clip {
            path,
            start: 0,
            offset: 0,
            length,
        });
        studio.session.tracks.push(track);
        studio.range_tool = true;
        let (sender, receiver) = std::sync::mpsc::channel();
        sender.send(Ok(crate::app::Job::Detected(None))).unwrap();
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
                        .show(ctx, |ui| studio.arrangement(ui, &mut None, None));
                },
            );
        }
        assert_eq!(studio.selected, Some((0, 0)));
        assert!(
            studio.can_edit(Action::Cut)
                && studio.can_edit(Action::Copy)
                && studio.can_edit(Action::Split)
        );
        studio.run(&ctx, Action::Copy);
        assert!(studio.can_edit(Action::Paste));
        studio.run(&ctx, Action::Split);
        assert_eq!(studio.session.tracks[0].clips[0].end(), 50_000);
        assert_eq!(studio.session.tracks[0].clips[1].offset, 50_000);
    }
}
