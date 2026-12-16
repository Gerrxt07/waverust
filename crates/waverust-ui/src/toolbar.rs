use crate::{theme::Palette, timeline::grid::time};
use eframe::egui::{self, Color32, Context, Frame, Rect, RichText, Stroke, Ui, vec2};
use waverust_app::Studio;
use waverust_core::{Action, MAX_BPM, MIN_BPM, STEPS_PER_BAR, beat_frames, display_name};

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

pub fn command_bars(
    studio: &mut Studio,
    logo: Option<&egui::TextureHandle>,
    ctx: &Context,
    palette: &Palette,
    command: &mut Option<Action>,
) {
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
                if let Some(logo) = logo {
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
                    if studio.dirty {
                        ui.label(RichText::new("•").color(accent));
                    }
                    let title = studio
                        .path
                        .as_deref()
                        .map_or_else(|| "Untitled project".into(), display_name);
                    ui.add(egui::Label::new(RichText::new(&title).color(palette.muted)).truncate())
                        .on_hover_text(title);
                });
            });
        });

    egui::TopBottomPanel::top("editor_tools")
        .frame(
            Frame::new()
                .fill(palette.panel)
                .inner_margin(egui::Margin::symmetric(12, 9)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.scope(|ui| {
                    let editor = ui.selectable_label(!studio.beat_mode, "Editor");
                    let beat = ui.selectable_label(studio.beat_mode, "Beat Maker");
                    if (editor.clicked() && studio.beat_mode)
                        || (beat.clicked() && !studio.beat_mode)
                    {
                        *command = Some(Action::Mode);
                    }
                });
                ui.separator();
                let running = studio.playing || studio.beat_playing;
                let play_tool = if running {
                    TransportIcon::Pause
                } else {
                    TransportIcon::Play
                };
                let play_hint = if running {
                    "Pause"
                } else if studio.beat_mode {
                    "Loop pattern"
                } else {
                    "Play"
                };
                if transport_button(ui, palette, play_tool, play_hint).clicked() {
                    *command = Some(Action::Play);
                }
                if transport_button(ui, palette, TransportIcon::Stop, "Stop / Return to start")
                    .clicked()
                {
                    *command = Some(Action::Stop);
                }
                let position = if studio.beat_mode {
                    let steps = studio.session.pattern.bars * STEPS_PER_BAR;
                    let at = (studio.beat_position as f64 / (beat_frames(studio.session.bpm) / 4.0))
                        .floor() as usize
                        % steps;
                    format!("{}.{}", at / 16 + 1, at % 16 + 1)
                } else {
                    time(studio.cursor)
                };
                ui.add_sized(
                    [104.0, 28.0],
                    egui::Label::new(
                        RichText::new(position)
                            .monospace()
                            .size(15.0)
                            .color(palette.text),
                    ),
                );
                ui.separator();
                let mut bpm = studio.session.bpm;
                if ui
                    .add_enabled(
                        studio.pending.is_none(),
                        egui::DragValue::new(&mut bpm)
                            .speed(0.01)
                            .range(MIN_BPM..=MAX_BPM)
                            .fixed_decimals(2)
                            .suffix(" BPM"),
                    )
                    .on_hover_text("Project tempo · click to enter an exact BPM")
                    .changed()
                {
                    studio.store_undo();
                    studio.session.bpm = bpm;
                    studio.restart_beat();
                }
                if !studio.beat_mode
                    && ui
                        .add_enabled(
                            studio.session.end() > 0 && studio.pending.is_none(),
                            egui::Button::new("Detect tempo"),
                        )
                        .clicked()
                {
                    *command = Some(Action::Analyze);
                }
                if ui
                    .selectable_label(studio.preferences.snap, "Snap")
                    .on_hover_text(
                        "Snap moves to beats, clip edges or the playhead. Hold Alt to move freely.",
                    )
                    .clicked()
                {
                    *command = Some(Action::Snap);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Settings").clicked() {
                        *command = Some(Action::Settings);
                    }
                    if ui.button("Export WAV").clicked() {
                        *command = Some(Action::Export);
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Import audio")
                                    .color(palette.on_accent())
                                    .strong(),
                            )
                            .fill(accent),
                        )
                        .clicked()
                    {
                        *command = Some(Action::Import);
                    }
                });
            });
        });
}

pub fn status_bar(studio: &Studio, ctx: &Context, palette: &Palette) {
    egui::TopBottomPanel::bottom("status")
        .frame(
            Frame::new()
                .fill(palette.panel)
                .inner_margin(egui::Margin::symmetric(14, 7)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some((from, to)) = studio.range.filter(|_| !studio.beat_mode) {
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
                if !studio.beat_mode && studio.group.len() > 1 {
                    ui.label(format!("{} clips selected", studio.group.len()));
                    ui.separator();
                }
                if !studio.beat_mode
                    && studio.range.is_none()
                    && let Some(id) = studio.selected
                    && let Some(clip) = studio.clip(id)
                {
                    ui.label(
                        RichText::new(format!("Clip start  {}", time(clip.start))).monospace(),
                    );
                    ui.separator();
                }
                if studio.pending.is_some() {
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
                            egui::Label::new(RichText::new(&studio.status).color(palette.muted))
                                .truncate(),
                        )
                        .on_hover_text(&studio.status);
                    });
                });
            });
        });
}
