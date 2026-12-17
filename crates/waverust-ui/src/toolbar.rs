use crate::{
    theme::{MENU_BAR_H, MENU_ITEM_H, Palette, RADIUS},
    timeline::grid::time,
    widgets::{TransportIcon, capsule_divider, field, pill_toggle, readout, transport_button},
};
use eframe::egui::{
    self, Color32, Context, CornerRadius, Frame, Margin, RichText, Stroke, Ui, vec2,
};
use waverust_app::Studio;
use waverust_core::{Action, MAX_BPM, MIN_BPM, display_name};

fn menu_choice(
    ui: &mut Ui,
    studio: &Studio,
    palette: &Palette,
    action: Action,
    command: &mut Option<Action>,
) {
    ui.spacing_mut().interact_size.y = 22.0;
    ui.spacing_mut().button_padding = vec2(8.0, 2.0);
    let shortcut = studio
        .preferences
        .shortcuts
        .get(&action)
        .map(|binding| binding.key().to_string())
        .unwrap_or_default();
    let text = if shortcut.is_empty() {
        action.label().to_string()
    } else {
        format!("{}    {shortcut}", action.label())
    };
    let response = ui.add(
        egui::Button::new(RichText::new(text).size(12.0).color(palette.text))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(RADIUS as u8))
            .min_size(vec2(190.0, 22.0)),
    );
    if response.clicked() {
        *command = Some(action);
        ui.close();
    }
}

pub fn command_bars(
    studio: &mut Studio,
    logo: Option<&egui::TextureHandle>,
    ctx: &Context,
    palette: &Palette,
    command: &mut Option<Action>,
) {
    let accent = palette.accent;
    // Menu bar: 32 px on the titlebar ground with a hairline below; items 22 px.
    let bar_pad = ((MENU_BAR_H - MENU_ITEM_H) / 2.0) as i8;
    egui::TopBottomPanel::top("project_menu")
        .frame(
            Frame::new()
                .fill(palette.chrome)
                .inner_margin(Margin::symmetric(8, bar_pad))
                .stroke(Stroke::new(1.0_f32, palette.hairline)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().interact_size.y = MENU_ITEM_H;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(logo) = logo {
                    ui.image((logo.id(), vec2(18.0, 18.0)));
                }
                ui.label(
                    RichText::new("WaveRust")
                        .strong()
                        .size(13.5)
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
                    ("View", &[Action::ZoomIn, Action::ZoomOut, Action::ZoomFit]),
                    ("Transport", &[Action::Play, Action::Stop]),
                    ("Tracks", &[Action::AddTrack, Action::RemoveTrack]),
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
                    ui.spacing_mut().button_padding = vec2(8.0, 2.0);
                    ui.spacing_mut().interact_size.y = MENU_ITEM_H;
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    ui.visuals_mut().widgets.hovered.weak_bg_fill = palette.button;
                    ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
                    for &(label, actions) in menus {
                        ui.menu_button(RichText::new(label).size(12.0).color(palette.text), |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for &action in actions {
                                menu_choice(ui, studio, palette, action, command);
                            }
                        });
                    }
                    // Settings sits in the top menu bar beside Tracks, Tools and Analyze.
                    let settings = ui.add(
                        egui::Button::new(RichText::new("Settings").size(12.0).color(
                            if studio.settings {
                                accent
                            } else {
                                palette.text
                            },
                        ))
                        .fill(if studio.settings {
                            palette.panel.lerp_to_gamma(accent, 0.20)
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(RADIUS as u8)),
                    );
                    if settings.clicked() {
                        *command = Some(Action::Settings);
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

    egui::TopBottomPanel::top("master_output").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label("Master");
            let mut db = studio.preferences.master_db;
            let response = ui
                .add(
                    egui::Slider::new(&mut db, -60.0..=0.0)
                        .suffix(" dB")
                        .step_by(1.0),
                )
                .on_hover_text("Monitoring only. WAV export uses the project mix.");
            if response.changed() {
                studio.set_master_db(db);
            }
            if response.drag_stopped() || (response.changed() && !response.dragged()) {
                studio.persist_preferences();
            }
            let effect_clip = studio.selected.or_else(|| {
                let (from, to) = studio.range?;
                let track = studio
                    .session
                    .tracks
                    .iter()
                    .find(|track| Some(track.id) == studio.track)?;
                track
                    .clips
                    .iter()
                    .find(|clip| clip.start < to && clip.end() > from)
                    .map(|clip| clip.id)
            });
            ui.add_enabled_ui(
                (effect_clip.is_some() || studio.range.is_some()) && studio.pending.is_none(),
                |ui| {
                    ui.menu_button("Clip effects", |ui| {
                        if let Some(id) = effect_clip {
                            crate::effects::menu(ui, studio, id);
                        }
                        if studio.range.is_some() && ui.button("Insert silent clip").clicked() {
                            studio.generate_silence();
                        }
                    });
                },
            );
            let peak = studio.master_peak();
            let now = ui.input(|input| input.time);
            let clipped = ui.data_mut(|data| {
                let id = ui.id().with("master_clip_hold");
                if peak > 1.0 {
                    data.insert_temp(id, now + 1.0);
                }
                studio.playing && data.get_temp::<f64>(id).is_some_and(|until| now < until)
            });
            let text = if clipped {
                if peak > 0.0 {
                    format!("CLIP  {:+.1} dBFS", 20.0 * peak.log10())
                } else {
                    "CLIP".into()
                }
            } else if peak > 0.0 {
                format!("{:.1} dBFS", 20.0 * peak.log10())
            } else {
                "−∞ dBFS".into()
            };
            ui.add_sized(
                [120.0, 18.0],
                egui::ProgressBar::new(((20.0 * peak.log10() + 60.0) / 60.0).clamp(0.0, 1.0))
                    .fill(if clipped {
                        palette.mute
                    } else {
                        palette.accent
                    })
                    .text(text),
            );
        });
    });

    // Transport bar: 40 px on the panel ground, 6 px above and below.
    egui::TopBottomPanel::top("editor_tools")
        .frame(
            Frame::new()
                .fill(palette.panel)
                .inner_margin(Margin::symmetric(8, 6))
                .stroke(Stroke::new(1.0_f32, palette.hairline)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let running = studio.playing;
                let play_tool = if running {
                    TransportIcon::Pause
                } else {
                    TransportIcon::Play
                };
                if transport_button(ui, palette, play_tool, running, if running { "Pause" } else { "Play" })
                    .clicked()
                {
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

                ui.add_space(16.0);
                readout(ui, palette, &time(studio.cursor), 128.0, palette.text);

                ui.add_space(8.0);
                field(ui, palette, |ui| {
                    let mut bpm = studio.session.bpm;
                    let changed = ui
                        .add_enabled(
                            studio.pending.is_none(),
                            egui::DragValue::new(&mut bpm)
                                .speed(0.01)
                                .range(MIN_BPM..=MAX_BPM)
                                .fixed_decimals(2)
                                .suffix(" BPM"),
                        )
                        .on_hover_text("Project tempo · click to enter an exact BPM")
                        .changed();
                    if changed {
                        studio.store_undo();
                        studio.session.bpm = bpm;
                    }
                    changed
                });

                ui.add_space(8.0);
                if ui
                    .add_enabled(
                        studio.session.end() > 0 && studio.pending.is_none(),
                        egui::Button::new(RichText::new("Detect tempo").size(12.0))
                            .fill(palette.elevated)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(5))
                            .min_size(vec2(0.0, 26.0)),
                    )
                    .on_hover_text("Detect the project tempo from the selected or first clip")
                    .clicked()
                {
                    *command = Some(Action::Analyze);
                }

                ui.add_space(4.0);
                if pill_toggle(
                    ui,
                    palette,
                    "Snap",
                    studio.preferences.snap,
                    "Snap moves to beat and clip edges. Hold Option (macOS) or Alt (Windows) to move freely.",
                )
                .clicked()
                {
                    *command = Some(Action::Snap);
                }
            });
        });
}

pub fn status_bar(studio: &Studio, ctx: &Context, palette: &Palette) {
    egui::TopBottomPanel::bottom("status")
        .frame(
            Frame::new()
                .fill(palette.panel)
                .inner_margin(Margin::symmetric(8, 2))
                .stroke(Stroke::new(1.0_f32, palette.hairline)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().interact_size.y = 18.0;
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if studio.pending.is_some() {
                    ui.spinner();
                }
                if let Some((from, to)) = studio.range {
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
                if studio.group.len() > 1 {
                    ui.label(
                        RichText::new(format!("{} clips selected", studio.group.len()))
                            .size(11.5)
                            .color(palette.text),
                    );
                    capsule_divider(ui, palette);
                }
                if studio.range.is_none()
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
