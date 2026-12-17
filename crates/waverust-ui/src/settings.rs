use crate::{
    shortcuts,
    theme::Palette,
    widgets::{checkbox, segmented_pair},
};
use eframe::egui::{self, Context, RichText};
use waverust_app::Studio;
use waverust_core::{Action, Preferences, Theme, ZoomAnchor};

pub fn settings_panel(studio: &mut Studio, ctx: &Context) {
    let palette = Palette::new(&studio.preferences);
    let mut open = studio.settings;
    let mut changed = false;
    egui::Window::new("Settings")
        .open(&mut open)
        .default_width(440.0)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let viewport_height = (ctx.screen_rect().height() - 120.0).max(260.0);
            egui::ScrollArea::vertical()
                .max_height(viewport_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    palette.card_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Undo / redo steps");
                            let mut limit = studio.preferences.history_limit;
                            if ui.add(egui::DragValue::new(&mut limit).range(0..=256)).changed() {
                                studio.set_history_limit(limit);
                                changed = true;
                            }
                        });
                    });
                    palette.card_frame().show(ui, |ui| {
                        ui.label(RichText::new("Audio cache").strong().size(13.0));
                        ui.horizontal(|ui| {
                            ui.label("Decoded blocks in RAM");
                            if ui.add(egui::DragValue::new(&mut studio.preferences.audio_cache_mib)
                                .range(1..=256).suffix(" MiB")).changed()
                            {
                                waverust_core::set_audio_cache_mib(studio.preferences.audio_cache_mib);
                                changed = true;
                            }
                        });
                    });
                    palette.card_frame().show(ui, |ui| {
                        ui.label(RichText::new("Project files").strong().size(13.0));
                        changed |= checkbox(ui, &palette, &mut studio.preferences.autosave, "Create recovery snapshots").changed();
                        changed |= checkbox(ui, &palette, &mut studio.preferences.project_backups, "Keep previous saved version (.wave.bak)").changed();
                    });
                    palette.card_frame().show(ui, |ui| {
                        use waverust_storage::codec::WavEncoding;
                        ui.label(RichText::new("WAV export").strong().size(13.0));
                        let options = &mut studio.wav_options;
                        egui::ComboBox::from_id_salt("wav_rate")
                            .selected_text(format!("{} Hz", options.sample_rate))
                            .show_ui(ui, |ui| {
                                for rate in [44_100, 48_000, 88_200, 96_000] {
                                    ui.selectable_value(&mut options.sample_rate, rate, format!("{rate} Hz"));
                                }
                            });
                        egui::ComboBox::from_id_salt("wav_encoding")
                            .selected_text(match options.encoding {
                                WavEncoding::Pcm16 => "16-bit PCM",
                                WavEncoding::Pcm24 => "24-bit PCM",
                                WavEncoding::Float32 => "32-bit float",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut options.encoding, WavEncoding::Pcm16, "16-bit PCM");
                                ui.selectable_value(&mut options.encoding, WavEncoding::Pcm24, "24-bit PCM");
                                ui.selectable_value(&mut options.encoding, WavEncoding::Float32, "32-bit float");
                            });
                        ui.add_enabled_ui(options.encoding != WavEncoding::Float32, |ui| {
                            checkbox(ui, &palette, &mut options.dither, "Dither integer PCM");
                        });
                        checkbox(ui, &palette, &mut options.mono, "Export mono");
                        checkbox(ui, &palette, &mut studio.export_selected_track, "Selected track only");
                        checkbox(ui, &palette, &mut studio.export_selected_range, "Selected time range only");
                    });

                    palette.card_frame().show(ui, |ui| {
                        ui.label(RichText::new("Audio output").strong().size(13.0));
                        let mut db = studio.preferences.master_db;
                        let master = ui.add(egui::Slider::new(&mut db, -60.0..=0.0).step_by(1.0).suffix(" dB").text("Master"))
                            .on_hover_text("Monitoring only");
                        if master.changed() {
                            studio.edit_master_db(db, (master.dragged() || master.drag_stopped()).then_some(waverust_core::history::Gesture::Master));
                        }
                        if master.drag_stopped() || (master.changed() && !master.dragged()) {
                            studio.persist_preferences();
                        }
                        let device = &mut studio.preferences.output_device;
                        egui::ComboBox::from_id_salt("output_device")
                            .selected_text(device.as_deref().unwrap_or("System default"))
                            .show_ui(ui, |ui| {
                                changed |= ui.selectable_value(device, None, "System default").changed();
                                match waverust_audio::Output::devices() {
                                    Ok(devices) => {
                                        for name in devices {
                                            changed |= ui.selectable_value(device, Some(name.clone()), name).changed();
                                        }
                                    }
                                    Err(error) => { ui.label(error.to_string()); }
                                }
                            });
                        let buffer = &mut studio.preferences.audio_buffer_frames;
                        egui::ComboBox::from_id_salt("audio_buffer")
                            .selected_text(buffer.map_or_else(|| "Default buffer size".into(), |frames| format!("{frames} frames")))
                            .show_ui(ui, |ui| {
                                changed |= ui.selectable_value(buffer, None, "Default buffer size").changed();
                                for frames in [64, 128, 256, 512, 1024, 2048, 4096] {
                                    changed |= ui.selectable_value(buffer, Some(frames), format!("{frames} frames")).changed();
                                }
                            });
                        changed |= checkbox(
                            ui,
                            &palette,
                            &mut studio.preferences.loop_playback,
                            "Loop playback",
                        )
                        .changed();
                    });

                    palette.card_frame().show(ui, |ui| {
                        ui.label(RichText::new("Timeline").strong().size(13.0));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Zoom around").size(12.0).color(palette.muted));
                            let pointer_active =
                                studio.preferences.zoom_anchor == ZoomAnchor::Pointer;
                            if let Some(is_pointer) = segmented_pair(
                                ui,
                                &palette,
                                "Playhead",
                                "Mouse pointer",
                                pointer_active,
                            ) {
                                studio.preferences.zoom_anchor = if is_pointer {
                                    ZoomAnchor::Pointer
                                } else {
                                    ZoomAnchor::Playhead
                                };
                                changed = true;
                            }
                        });
                    });

                    palette.card_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new("Snapping & overlaps")
                                .strong()
                                .size(13.0),
                        );
                        ui.add_space(4.0);
                        changed |= checkbox(
                            ui,
                            &palette,
                            &mut studio.preferences.snap,
                            "Enable snapping",
                        )
                        .changed();
                        changed |= checkbox(
                            ui,
                            &palette,
                            &mut studio.preferences.snap_to_beat,
                            "Snap to beat grid",
                        )
                        .changed();
                        changed |= checkbox(
                            ui,
                            &palette,
                            &mut studio.preferences.snap_to_clip_edges,
                            "Snap to clip edges and playhead",
                        )
                        .changed();
                        changed |= checkbox(
                            ui,
                            &palette,
                            &mut studio.preferences.auto_overlap,
                            "Allow automatic overlaps",
                        )
                        .on_hover_text(
                            "When off, moving clips push clear of clips already on the destination track.",
                        )
                        .changed();
                        changed |= checkbox(
                            ui,
                            &palette,
                            &mut studio.preferences.auto_crossfade,
                            "Automatic crossfades on overlapping clips",
                        )
                        .changed();
                        ui.label(
                            RichText::new(
                                "Hold Option (macOS) or Alt (Windows) while dragging to bypass snapping and overlap avoidance.",
                            )
                            .size(11.5)
                            .color(palette.muted),
                        );
                    });

                    palette.card_frame().show(ui, |ui| {
                        ui.label(RichText::new("Workflow").strong().size(13.0));
                        ui.add_space(4.0);
                        changed |= checkbox(
                            ui,
                            &palette,
                            &mut studio.preferences.drag_drop,
                            "Drag and drop clips and audio files",
                        )
                        .changed();
                        changed |= checkbox(
                            ui,
                            &palette,
                            &mut studio.preferences.cancel_drop_on_track_list,
                            "Cancel file drops over the track list",
                        )
                        .changed();
                        changed |= checkbox(
                            ui,
                            &palette,
                            &mut studio.preferences.track_reorder,
                            "Reorder tracks by dragging headers",
                        )
                        .changed();
                        changed |= checkbox(
                            ui,
                            &palette,
                            &mut studio.preferences.animations,
                            "Interface animations",
                        )
                        .changed();
                    });

                    palette.card_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Appearance").strong().size(13.0));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Reset colors").clicked() {
                                        *studio.preferences.colors_mut() =
                                            studio.preferences.theme.colors();
                                        changed = true;
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Theme").size(12.0).color(palette.muted));
                            let dark_active = studio.preferences.theme == Theme::Dark;
                            if let Some(is_dark) =
                                segmented_pair(ui, &palette, "Light", "Dark", dark_active)
                            {
                                studio.preferences.theme = if is_dark {
                                    Theme::Dark
                                } else {
                                    Theme::Light
                                };
                                changed = true;
                            }
                        });
                        ui.add_space(4.0);
                        egui::Grid::new("appearance").num_columns(2).show(ui, |ui| {
                            let colors = studio.preferences.colors_mut();
                            for (label, value) in [
                                ("Accent", &mut colors.accent),
                                ("Timeline", &mut colors.background),
                                ("Beat grid", &mut colors.grid),
                                ("Playhead", &mut colors.playhead),
                            ] {
                                ui.label(RichText::new(label).size(12.0));
                                changed |= ui.color_edit_button_srgb(value).changed();
                                ui.end_row();
                            }
                        });
                    });

                    palette.card_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Keyboard shortcuts").strong().size(13.0));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Restore defaults").clicked() {
                                        studio.preferences.shortcuts =
                                            Preferences::default().shortcuts;
                                        studio.binding = None;
                                        changed = true;
                                    }
                                },
                            );
                        });
                        ui.label(
                            RichText::new(
                                "Click a binding and press a key combination. Reusing one moves it to the new action.",
                            )
                            .size(11.5)
                            .color(palette.muted),
                        );
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                            egui::Grid::new("shortcuts")
                                .striped(true)
                                .min_col_width(110.0)
                                .show(ui, |ui| {
                                    for action in Action::ALL {
                                        ui.label(RichText::new(action.label()).size(12.0));
                                        let label = if studio.binding == Some(action) {
                                            "Press keys…".into()
                                        } else {
                                            studio.preferences.shortcuts.get(&action).map_or_else(
                                                || "Unassigned".into(),
                                                |b| shortcuts::format_binding(ctx, b),
                                            )
                                        };
                                        if ui
                                            .button(RichText::new(label).monospace().size(11.5))
                                            .clicked()
                                        {
                                            studio.binding = Some(action);
                                        }
                                        if ui.small_button("Clear").clicked() {
                                            studio.preferences.shortcuts.remove(&action);
                                            studio.binding = None;
                                            changed = true;
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                    });
                });
        });
    studio.settings = open;
    if !open {
        studio.binding = None;
    }
    if changed {
        studio.persist_preferences();
        studio.update_mix();
    }
}
