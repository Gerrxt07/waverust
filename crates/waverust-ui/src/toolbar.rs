use crate::{
    theme::Palette,
    timeline::grid::time,
    widgets::{accent_button, capsule_divider, pill_toggle, segmented_pair},
};
use eframe::egui::{
    self, Color32, Context, CornerRadius, Frame, Margin, Rect, RichText, Stroke, Ui, vec2,
};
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
    active: bool,
    hint: &str,
) -> egui::Response {
    let fill = if active {
        palette.panel.lerp_to_gamma(palette.accent, 0.25)
    } else {
        palette.button
    };
    let stroke = if active {
        Stroke::new(1.0_f32, palette.accent)
    } else {
        Stroke::new(1.0_f32, palette.hairline)
    };
    let response = ui
        .add_sized(
            [30.0, 26.0],
            egui::Button::new("")
                .fill(fill)
                .stroke(stroke)
                .corner_radius(CornerRadius::same(4)),
        )
        .on_hover_text(hint);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), hint));
    let at = response.rect.center();
    let painter = ui.painter();
    match icon {
        TransportIcon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at + vec2(-3.5, -5.5),
                    at + vec2(5.5, 0.0),
                    at + vec2(-3.5, 5.5),
                ],
                palette.accent,
                Stroke::NONE,
            ));
        }
        TransportIcon::Pause => {
            for x in [-4.0, 1.5] {
                painter.rect_filled(
                    Rect::from_min_size(at + vec2(x, -5.5), vec2(2.5, 11.0)),
                    1,
                    palette.text,
                );
            }
        }
        TransportIcon::Stop => {
            painter.rect_filled(Rect::from_center_size(at, vec2(9.5, 9.5)), 1, palette.text);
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
                .inner_margin(Margin::symmetric(12, 4))
                .stroke(Stroke::new(1.0_f32, palette.hairline)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if let Some(logo) = logo {
                    ui.image((logo.id(), vec2(18.0, 18.0)));
                }
                ui.label(
                    RichText::new("WaveRust")
                        .strong()
                        .size(13.0)
                        .color(palette.text),
                );
                capsule_divider(ui, palette);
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
                    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    for &(label, actions) in menus {
                        ui.menu_button(RichText::new(label).size(12.0).color(palette.text), |ui| {
                            for &action in actions {
                                choice(ui, action.label(), action, command);
                            }
                        });
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if studio.dirty {
                        ui.label(RichText::new("●").size(9.0).color(accent))
                            .on_hover_text("Unsaved changes");
                    }
                    let title = studio
                        .path
                        .as_deref()
                        .map_or_else(|| "Untitled project".into(), display_name);
                    ui.add(
                        egui::Label::new(RichText::new(&title).size(12.0).color(palette.muted))
                            .truncate(),
                    )
                    .on_hover_text(title);
                });
            });
        });

    egui::TopBottomPanel::top("editor_tools")
        .frame(
            Frame::new()
                .fill(palette.panel)
                .inner_margin(Margin::symmetric(12, 7))
                .stroke(Stroke::new(1.0_f32, palette.hairline)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if segmented_pair(ui, palette, "Editor", "Beat Maker", studio.beat_mode).is_some() {
                    *command = Some(Action::Mode);
                }

                capsule_divider(ui, palette);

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
                if transport_button(ui, palette, play_tool, running, play_hint).clicked() {
                    *command = Some(Action::Play);
                }
                if transport_button(
                    ui,
                    palette,
                    TransportIcon::Stop,
                    false,
                    "Stop / Return to start",
                )
                .clicked()
                {
                    *command = Some(Action::Stop);
                }

                let position = if studio.beat_mode {
                    let steps = studio.session.pattern.bars * STEPS_PER_BAR;
                    let at = (studio.beat_position as f64 / (beat_frames(studio.session.bpm) / 4.0))
                        .floor() as usize
                        % steps;
                    format!("{}.{:02}", at / 16 + 1, at % 16 + 1)
                } else {
                    time(studio.cursor)
                };

                palette.readout_frame().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add_sized(
                        [76.0, 18.0],
                        egui::Label::new(
                            RichText::new(position)
                                .monospace()
                                .strong()
                                .size(13.5)
                                .color(palette.text),
                        ),
                    );
                    capsule_divider(ui, palette);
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
                });

                if !studio.beat_mode
                    && ui
                        .add_enabled(
                            studio.session.end() > 0 && studio.pending.is_none(),
                            egui::Button::new(RichText::new("Detect tempo").size(12.0)),
                        )
                        .clicked()
                {
                    *command = Some(Action::Analyze);
                }
                if pill_toggle(
                    ui,
                    palette,
                    "Snap",
                    studio.preferences.snap,
                    "Snap moves to beats, clip edges or the playhead. Hold Alt to move freely.",
                )
                .clicked()
                {
                    *command = Some(Action::Snap);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(RichText::new("Settings").size(12.0)).clicked() {
                        *command = Some(Action::Settings);
                    }
                    if ui.button(RichText::new("Export WAV").size(12.0)).clicked() {
                        *command = Some(Action::Export);
                    }
                    if accent_button(ui, palette, "Import audio").clicked() {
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
                .fill(palette.chrome)
                .inner_margin(Margin::symmetric(12, 5))
                .stroke(Stroke::new(1.0_f32, palette.hairline)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if studio.pending.is_some() {
                    ui.spinner();
                }
                if let Some((from, to)) = studio.range.filter(|_| !studio.beat_mode) {
                    ui.label(
                        RichText::new(format!(
                            "Selection  {} – {}  ·  {}",
                            time(from),
                            time(to),
                            time(to - from)
                        ))
                        .monospace()
                        .size(11.5)
                        .color(palette.text),
                    );
                    capsule_divider(ui, palette);
                }
                if !studio.beat_mode && studio.group.len() > 1 {
                    ui.label(
                        RichText::new(format!("{} clips selected", studio.group.len()))
                            .size(11.5)
                            .color(palette.text),
                    );
                    capsule_divider(ui, palette);
                }
                if !studio.beat_mode
                    && studio.range.is_none()
                    && let Some(id) = studio.selected
                    && let Some(clip) = studio.clip(id)
                {
                    ui.label(
                        RichText::new(format!("Clip start  {}", time(clip.start)))
                            .monospace()
                            .size(11.5)
                            .color(palette.text),
                    );
                    capsule_divider(ui, palette);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                            .monospace()
                            .size(11.5)
                            .color(palette.muted),
                    );
                    capsule_divider(ui, palette);
                    ui.label(
                        RichText::new(format!("Cursor  {}", time(studio.cursor)))
                            .monospace()
                            .size(11.5)
                            .color(palette.muted),
                    );
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&studio.status)
                                    .size(11.5)
                                    .color(palette.muted),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&studio.status);
                    });
                });
            });
        });
}
