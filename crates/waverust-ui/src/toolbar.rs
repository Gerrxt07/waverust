use crate::locale::text as tr;
use crate::{
    theme::{MENU_BAR_H, MENU_ITEM_H, Palette, RADIUS},
    timeline::grid::time,
    widgets::{
        TransportIcon, capsule_divider, control_feedback, fader, field, readout, segmented_pair,
        transport_button,
    },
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
    let label = crate::settings::action_label(action, studio.preferences.language);
    let text = if shortcut.is_empty() {
        label.to_owned()
    } else {
        format!("{label}    {shortcut}")
    };
    let response = ui.add_enabled(
        action != Action::SeparateStems || studio.can_edit(action),
        egui::Button::new(RichText::new(text).size(12.0).color(palette.text))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(RADIUS as u8))
            .min_size(vec2(190.0, 22.0)),
    );
    control_feedback(ui, &response, palette.accent);
    if response.clicked() {
        *command = Some(action);
        ui.close();
    }
}

fn download_menu(ui: &mut Ui, studio: &mut Studio) {
    ui.add_enabled_ui(studio.pending.is_none(), |ui| {
        ui.menu_button(tr(ui, "Direct Download…"), |ui| {
            let id = ui.id().with("download_link");
            let mut url = ui.data_mut(|data| data.remove_temp::<String>(id).unwrap_or_default());
            ui.label(tr(ui, "Link to an audio file or media page"));
            let input = ui.add(egui::TextEdit::singleline(&mut url).hint_text("https://…"));
            if url.is_empty() && !input.has_focus() {
                input.request_focus();
            }
            ui.label(tr(
                ui,
                "Only download audio you have permission to download.",
            ));
            let enter =
                input.lost_focus() && ui.input(|events| events.key_pressed(egui::Key::Enter));
            let clicked = ui
                .add_enabled(
                    !url.trim().is_empty(),
                    egui::Button::new(tr(ui, "Download to new track")),
                )
                .clicked();
            if clicked || (enter && !url.trim().is_empty()) {
                studio.download_audio(&url);
                ui.close();
            } else {
                ui.data_mut(|data| data.insert_temp(id, url));
            }
        });
    });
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
                            Action::OpenRelink,
                            Action::Recover,
                            Action::Import,
                            Action::Save,
                            Action::SaveAs,
                            Action::SavePortable,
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
                            Action::MergeClips,
                            Action::SeparateStems,
                            Action::Delete,
                        ],
                    ),
                    (
                        "Select",
                        &[Action::ClearRange, Action::Crop, Action::RippleDelete],
                    ),
                    ("View", &[Action::ZoomIn, Action::ZoomOut, Action::ZoomFit]),
                    (
                        "Tracks",
                        &[
                            Action::AddTrack,
                            Action::RemoveTrack,
                            Action::Play,
                            Action::Stop,
                        ],
                    ),
                    (
                        "Tools",
                        &[
                            Action::SampleBuilder,
                            Action::RangeTool,
                            Action::Split,
                            Action::TrimStart,
                            Action::TrimEnd,
                            Action::Snap,
                        ],
                    ),
                    (
                        "Analyze",
                        &[Action::Analyze, Action::SetBeat, Action::Spectrogram],
                    ),
                ];
                ui.scope(|ui| {
                    ui.spacing_mut().button_padding = vec2(8.0, 2.0);
                    ui.spacing_mut().interact_size.y = MENU_ITEM_H;
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    ui.visuals_mut().widgets.hovered.weak_bg_fill = palette.button;
                    ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
                    for &(label, actions) in menus {
                        let menu = ui.menu_button(
                            RichText::new(tr(ui, label)).size(12.0).color(palette.text),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                for &action in actions {
                                    menu_choice(ui, studio, palette, action, command);
                                    if action == Action::Import {
                                        download_menu(ui, studio);
                                    }
                                }
                                if label == "Tracks" {
                                    ui.separator();
                                    track_options(ui, studio);
                                } else if label == "Edit"
                                    && let Some(id) = studio.selected
                                {
                                    crate::clip_name::menu(ui, studio, id);
                                }
                            },
                        );
                        control_feedback(ui, &menu.response, accent);
                    }
                    // Settings sits in the top menu bar beside Tracks, Tools and Analyze.
                    let settings = ui.add(
                        egui::Button::new(
                            RichText::new(crate::settings::action_label(
                                Action::Settings,
                                studio.preferences.language,
                            ))
                            .size(12.0)
                            .color(if studio.settings {
                                accent
                            } else {
                                palette.text
                            }),
                        )
                        .fill(if studio.settings {
                            palette.panel.lerp_to_gamma(accent, 0.20)
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(RADIUS as u8)),
                    );
                    control_feedback(ui, &settings, accent);
                    if settings.clicked() {
                        *command = Some(Action::Settings);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if studio.dirty {
                        ui.label(RichText::new("●").size(9.0).color(accent))
                            .on_hover_text(tr(ui, "Unsaved changes"));
                    }
                    let title = studio
                        .path
                        .as_deref()
                        .map_or_else(|| tr(ui, "Untitled project").into(), display_name);
                    ui.add(
                        egui::Label::new(RichText::new(&title).size(12.0).color(palette.muted))
                            .truncate(),
                    )
                    .on_hover_text(title);
                });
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
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if transport_button(
                    ui,
                    palette,
                    TransportIcon::Stop,
                    false,
                    tr(ui, "Stop / Return to start"),
                )
                .clicked()
                {
                    *command = Some(Action::Stop);
                }

                let running = studio.playing;
                let play_tool = if running {
                    TransportIcon::Pause
                } else {
                    TransportIcon::Play
                };
                if transport_button(
                    ui,
                    palette,
                    play_tool,
                    running,
                    tr(ui, if running { "Pause" } else { "Play" }),
                )
                .clicked()
                {
                    *command = Some(Action::Play);
                }
                ui.add_space(12.0);
                if segmented_pair(
                    ui,
                    palette,
                    tr(ui, "Move"),
                    tr(ui, "Select"),
                    studio.range_tool,
                )
                .is_some()
                {
                    *command = Some(Action::RangeTool);
                }
                ui.add_space(12.0);
                let ticks = ((studio.cursor as f64 - studio.session.anchor as f64)
                    / waverust_core::beat_frames(studio.session.bpm)
                    * 960.0)
                    .floor() as i64;
                let beat = ticks.div_euclid(960);
                let position = format!(
                    "{:>3}. {}. {}. {:03}",
                    beat.div_euclid(4) + 1,
                    beat.rem_euclid(4) + 1,
                    ticks.rem_euclid(960) / 240 + 1,
                    ticks.rem_euclid(240)
                );
                readout(ui, palette, &position, 128.0, palette.text)
                    .on_hover_text(tr(ui, "Bar, beat, sixteenth and tick"));
                readout(ui, palette, &time(studio.cursor), 92.0, palette.muted);

                ui.add_space(16.0);
                field(ui, palette, |ui| {
                    let mut bpm = studio.session.bpm;
                    let response = ui
                        .add_enabled(
                            studio.pending.is_none(),
                            egui::DragValue::new(&mut bpm)
                                .speed(0.01)
                                .range(MIN_BPM..=MAX_BPM)
                                .fixed_decimals(2)
                                .suffix(" BPM"),
                        )
                        .on_hover_text(tr(ui, "Project tempo · click to enter an exact BPM"));
                    control_feedback(ui, &response, palette.accent);
                    if response.changed() {
                        studio.store_grouped_undo(
                            (response.dragged() || response.drag_stopped())
                                .then_some(waverust_core::history::Gesture::Tempo),
                        );
                        studio.session.bpm = bpm;
                        studio.refresh_playing_mix();
                    }
                    response.changed()
                });
                let lang = studio.preferences.language;
                if ui
                    .selectable_label(studio.preferences.loop_playback, lang.text("Loop", "Loop"))
                    .clicked()
                {
                    studio.preferences.loop_playback = !studio.preferences.loop_playback;
                    studio.persist_preferences();
                    studio.update_mix();
                }
                if ui
                    .add_enabled(
                        studio.range.is_some(),
                        egui::Button::new(lang.text("Loop selection", "Auswahl loopen")),
                    )
                    .clicked()
                    && let Some((from, to)) = studio.range
                    && from < to
                {
                    studio.store_undo();
                    studio.session.loop_range = Some([from, to]);
                    studio.preferences.loop_playback = true;
                    studio.persist_preferences();
                    studio.update_mix();
                }
                if studio.session.loop_range.is_some()
                    && ui
                        .small_button(lang.text("Clear loop", "Loop löschen"))
                        .clicked()
                {
                    studio.store_undo();
                    studio.session.loop_range = None;
                    studio.update_mix();
                }
                let label = studio.preferences.language.text("Metronome", "Metronom");
                if ui
                    .selectable_label(studio.preferences.metronome, label)
                    .clicked()
                {
                    studio.preferences.metronome = !studio.preferences.metronome;
                    studio.refresh_playing_mix();
                    studio.persist_preferences();
                }
                if studio.preferences.show_playback_meter {
                    ui.add_space(16.0);
                    ui.allocate_ui_with_layout(
                        vec2(336.0, 32.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            playback_meter(ui, studio, palette);
                            monitor_volume(ui, studio);
                        },
                    );
                }
            });
        });
}

fn monitor_volume(ui: &mut Ui, studio: &mut Studio) {
    let lang = studio.preferences.language;
    let label = lang.text("Monitor volume", "Abhörlautstärke");
    let mut db = studio.preferences.master_db;
    ui.add_space(8.0);
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = 72.0;
            fader(
                ui,
                true,
                egui::Slider::new(&mut db, -60.0..=0.0)
                    .step_by(1.0)
                    .suffix(" dB"),
            )
            .on_hover_text(lang.text(
                "Playback volume. The exported mix uses its own levels.",
                "Ändert die Wiedergabelautstärke. Der Export nutzt eigene Pegel.",
            ))
            .on_hover_text(label)
        })
        .inner;
    if response.changed() {
        studio.edit_master_db(
            db,
            (response.dragged() || response.drag_stopped())
                .then_some(waverust_core::history::Gesture::Master),
        );
    }
    if response.drag_stopped() || (response.changed() && !response.dragged()) {
        studio.persist_preferences();
    }
}

#[derive(Clone, Copy)]
struct MeterDisplay {
    db: [f32; 2],
    clip_until: f64,
}

impl Default for MeterDisplay {
    fn default() -> Self {
        Self {
            db: [-60.0; 2],
            clip_until: f64::NEG_INFINITY,
        }
    }
}

fn playback_meter(ui: &mut Ui, studio: &Studio, palette: &Palette) {
    let id = ui.id().with("playback_peaks");
    let (now, dt) = ui.input(|input| (input.time, input.stable_dt));
    let peaks = studio.take_playback_peaks();
    let mut display = ui
        .data_mut(|data| data.get_temp::<MeterDisplay>(id))
        .unwrap_or_default();
    if studio.playing {
        if peaks.into_iter().any(|peak| peak > 1.0) {
            display.clip_until = now + 0.8;
        }
        for (db, peak) in display.db.iter_mut().zip(peaks) {
            let current = (20.0 * peak.log10()).max(-60.0);
            *db = current.max(*db - 36.0 * dt);
        }
    } else {
        display = MeterDisplay::default();
    }
    ui.data_mut(|data| data.insert_temp(id, display));

    let clipped = now < display.clip_until;
    let db = display.db[0].max(display.db[1]);
    let caption = if clipped {
        "CLIP".into()
    } else if db > -60.0 {
        format!("{db:.0} dBFS")
    } else {
        "−∞ dBFS".into()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(176.0, 28.0), egui::Sense::hover());
    response.on_hover_text(format!(
        "Stereo playback peaks after monitoring volume
{caption}"
    ));
    let painter = ui.painter();
    let font = egui::FontId::monospace(10.0);
    for (index, label) in ["L", "R"].into_iter().enumerate() {
        let y = rect.top() + 5.0 + index as f32 * 12.0;
        painter.text(
            egui::pos2(rect.left(), y + 3.0),
            egui::Align2::LEFT_CENTER,
            label,
            font.clone(),
            palette.muted,
        );
        let bar = egui::Rect::from_min_size(egui::pos2(rect.left() + 13.0, y), vec2(99.0, 6.0));
        painter.rect_filled(bar, 2.0, palette.recessed);
        let level = ((display.db[index] + 60.0) / 60.0).clamp(0.0, 1.0);
        if level > 0.0 {
            let fill = egui::Rect::from_min_size(bar.min, vec2(bar.width() * level, bar.height()));
            painter.rect_filled(
                fill,
                2.0,
                if clipped {
                    palette.mute
                } else {
                    palette.accent
                },
            );
        }
    }
    painter.text(
        egui::pos2(rect.left() + 120.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        caption,
        font,
        if clipped { palette.mute } else { palette.text },
    );
}

fn track_options(ui: &mut Ui, studio: &mut Studio) {
    if ui
        .checkbox(&mut studio.preferences.snap, tr(ui, "Enable snapping"))
        .changed()
    {
        studio.persist_preferences();
    }
    let (grid, bars) = (
        studio.preferences.snap_to_beat,
        studio.preferences.snap_to_bar,
    );
    let grid_label = if !grid {
        "Off"
    } else if bars {
        "Bars"
    } else {
        "Beats"
    };
    ui.menu_button(
        format!("{} · {}", tr(ui, "Snap to grid"), tr(ui, grid_label)),
        |ui| {
            for (label, enabled, bars_only) in [
                ("Off", false, false),
                ("Beats", true, false),
                ("Bars", true, true),
            ] {
                if ui
                    .selectable_label(label == grid_label, tr(ui, label))
                    .clicked()
                {
                    studio.preferences.snap_to_beat = enabled;
                    studio.preferences.snap_to_bar = bars_only;
                    studio.preferences.snap |= enabled;
                    studio.persist_preferences();
                    ui.close();
                }
            }
        },
    );
    let enabled = studio.preferences.snap_to_clip_edges;
    ui.menu_button(
        format!(
            "{} · {}",
            tr(ui, "Snap to clip edges"),
            tr(ui, if enabled { "On" } else { "Off" })
        ),
        |ui| {
            for value in [false, true] {
                if ui
                    .selectable_label(value == enabled, tr(ui, if value { "On" } else { "Off" }))
                    .clicked()
                {
                    studio.preferences.snap_to_clip_edges = value;
                    studio.preferences.snap |= value;
                    studio.persist_preferences();
                    ui.close();
                }
            }
        },
    );
    ui.add_enabled_ui(studio.pending.is_none(), |ui| {
        ui.menu_button(tr(ui, "Master dynamics"), |ui| master_dynamics(ui, studio));
    });
}

fn master_dynamics(ui: &mut Ui, studio: &mut Studio) {
    let mut settings = studio.session.dynamics;
    let drag = crate::effects::dynamics_controls(ui, &mut settings);
    studio.edit_dynamics(settings, drag);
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
                if let Some(progress) = &studio.job_progress {
                    ui.add_sized(
                        [92.0, 14.0],
                        egui::ProgressBar::new(progress.fraction())
                            .fill(palette.panel.lerp_to_gamma(palette.accent, 0.55))
                            .animate(studio.preferences.animations)
                            .show_percentage(),
                    );
                    let cancel = ui.small_button(tr(ui, "Cancel"));
                    control_feedback(ui, &cancel, palette.accent);
                    if cancel.clicked() {
                        progress.cancel();
                    }
                } else if studio.pending.is_some() && studio.preferences.animations {
                    ui.spinner();
                }
                if let Some((from, to)) = studio.range {
                    ui.label(
                        RichText::new(format!(
                            "{}  {} – {}  ·  {}",
                            tr(ui, "Selection"),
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
                        RichText::new(format!(
                            "{} {}",
                            studio.group.len(),
                            tr(ui, "clips selected")
                        ))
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
                        RichText::new(format!("{}  {}", tr(ui, "Clip start"), time(clip.start)))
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
                        RichText::new(format!("{}  {}", tr(ui, "Cursor"), time(studio.cursor)))
                            .monospace()
                            .size(11.5)
                            .color(palette.muted),
                    );
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let emphasis =
                            status_emphasis(ui, &studio.status, studio.preferences.animations);
                        ui.add(
                            egui::Label::new(
                                RichText::new(crate::locale::status(
                                    studio.preferences.language,
                                    &studio.status,
                                ))
                                .size(11.5)
                                .color(palette.muted.lerp_to_gamma(palette.text, emphasis)),
                            )
                            .truncate(),
                        )
                        .on_hover_text(crate::locale::status(
                            studio.preferences.language,
                            &studio.status,
                        ));
                    });
                });
            });
        });
}

fn status_emphasis(ui: &Ui, status: &str, motion: bool) -> f32 {
    let now = ui.input(|input| input.time);
    let id = ui.id().with("status_emphasis");
    let started = ui.data_mut(|data| {
        let state = data
            .get_temp_mut_or_insert_with::<(String, Option<f64>)>(id, || (status.to_owned(), None));
        if state.0 != status {
            status.clone_into(&mut state.0);
            state.1 = motion.then_some(now);
        }
        if !motion {
            state.1 = None;
        }
        state.1
    });
    let Some(started) = started else { return 0.0 };
    let remaining = (1.0 - (now - started) as f32 / 0.32).clamp(0.0, 1.0);
    if remaining > 0.0 {
        ui.ctx().request_repaint();
    }
    remaining * remaining
}
