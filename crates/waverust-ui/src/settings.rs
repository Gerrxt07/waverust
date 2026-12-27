use crate::{
    shortcuts,
    theme::Palette,
    widgets::{checkbox, control_feedback, fader, segmented_pair},
};
use eframe::egui::{self, Context, RichText, Ui};
use waverust_app::{ExportScope, Studio};
use waverust_core::{Action, Preferences, Theme, ZoomAnchor};
use waverust_storage::{codec::WavEncoding, export::ExportFormat};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    General,
    Audio,
    Export,
    Appearance,
    Shortcuts,
}

impl Page {
    const MENU: [(Self, &'static str); 5] = [
        (Self::General, "General"),
        (Self::Audio, "Audio"),
        (Self::Export, "Export"),
        (Self::Appearance, "Appearance"),
        (Self::Shortcuts, "Shortcuts"),
    ];
}

pub fn settings_panel(studio: &mut Studio, ctx: &Context) {
    let palette = Palette::new(&studio.preferences);
    let mut open = studio.settings;
    let mut changed = false;
    let page_id = egui::Id::new("settings_page");
    let mut page = ctx
        .data(|data| data.get_temp::<Page>(page_id))
        .unwrap_or_default();
    egui::Window::new("Settings")
        .fade_in(studio.preferences.animations)
        .fade_out(studio.preferences.animations)
        .open(&mut open)
        .default_width(500.0)
        .min_width(420.0)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (value, label) in Page::MENU {
                    let tab = ui.selectable_value(&mut page, value, label);
                    control_feedback(ui, &tab, palette.accent);
                    if tab.changed() {
                        studio.binding = None;
                    }
                }
            });
            ui.separator();
            let height = (ctx.screen_rect().height() - 150.0).max(240.0);
            egui::ScrollArea::vertical()
                .id_salt(page as u8)
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    changed = match page {
                        Page::General => general(ui, studio, &palette),
                        Page::Audio => audio(ui, studio, &palette),
                        Page::Export => {
                            export(ui, studio, &palette);
                            false
                        }
                        Page::Appearance => appearance(ui, studio, &palette),
                        Page::Shortcuts => keyboard(ui, studio),
                    };
                });
        });
    ctx.data_mut(|data| data.insert_temp(page_id, page));
    studio.settings = open;
    if !open {
        studio.binding = None;
    }
    if changed {
        studio.persist_preferences();
        studio.update_mix();
    }
}

fn form(ui: &mut Ui, id: &'static str, contents: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .min_col_width(156.0)
        .spacing(egui::vec2(20.0, 9.0))
        .show(ui, contents);
}

fn row<R>(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui, egui::Id) -> R) -> R {
    let label = ui.label(label);
    let result = control(ui, label.id);
    ui.end_row();
    result
}

fn toggle(ui: &mut Ui, palette: &Palette, label: &str, enabled: &mut bool) -> bool {
    row(ui, label, |ui, id| {
        checkbox(ui, palette, enabled, "").labelled_by(id).changed()
    })
}

fn choice(
    ui: &mut Ui,
    id: egui::Id,
    caption: impl Into<egui::WidgetText>,
    content: impl FnOnce(&mut Ui),
) {
    egui::ComboBox::from_id_salt(id)
        .width(176.0)
        .truncate()
        .selected_text(caption)
        .show_ui(ui, content)
        .response
        .labelled_by(id);
}

fn general(ui: &mut Ui, studio: &mut Studio, palette: &Palette) -> bool {
    let mut changed = false;
    ui.heading("Editing");
    form(ui, "editor_settings", |ui| {
        let mut limit = studio.preferences.history_limit;
        if row(ui, "Undo / redo steps", |ui, id| {
            ui.add(egui::DragValue::new(&mut limit).range(0..=256))
                .labelled_by(id)
                .changed()
        }) {
            studio.set_history_limit(limit);
            changed = true;
        }
        let prefs = &mut studio.preferences;
        row(ui, "Zoom around", |ui, id| {
            let selected = match prefs.zoom_anchor {
                ZoomAnchor::Playhead => "Playhead",
                ZoomAnchor::Pointer => "Mouse pointer",
            };
            choice(ui, id, selected, |ui| {
                changed |= ui
                    .selectable_value(&mut prefs.zoom_anchor, ZoomAnchor::Playhead, "Playhead")
                    .changed();
                changed |= ui
                    .selectable_value(&mut prefs.zoom_anchor, ZoomAnchor::Pointer, "Mouse pointer")
                    .changed();
            });
        });
        changed |= toggle(ui, palette, "Automatic overlaps", &mut prefs.auto_overlap);
        changed |= toggle(
            ui,
            palette,
            "Automatic crossfades",
            &mut prefs.auto_crossfade,
        );
        changed |= toggle(ui, palette, "Drag and drop", &mut prefs.drag_drop);
        changed |= toggle(
            ui,
            palette,
            "Cancel drops on the track list",
            &mut prefs.cancel_drop_on_track_list,
        );
        changed |= toggle(
            ui,
            palette,
            "Reorder tracks by dragging",
            &mut prefs.track_reorder,
        );
    });
    ui.separator();
    ui.heading("Project files");
    form(ui, "project_settings", |ui| {
        changed |= toggle(
            ui,
            palette,
            "Recovery snapshots",
            &mut studio.preferences.autosave,
        );
        changed |= toggle(
            ui,
            palette,
            "Keep previous save (.wave.bak)",
            &mut studio.preferences.project_backups,
        );
    });
    changed
}

fn audio(ui: &mut Ui, studio: &mut Studio, palette: &Palette) -> bool {
    let mut changed = false;
    form(ui, "audio_settings", |ui| {
        let mut db = studio.preferences.master_db;
        let master = row(ui, "Monitor volume", |ui, id| {
            fader(
                ui,
                true,
                egui::Slider::new(&mut db, -60.0..=0.0)
                    .step_by(1.0)
                    .suffix(" dB"),
            )
            .labelled_by(id)
            .on_hover_text("Playback volume. The exported mix uses its own levels.")
        });
        if master.changed() {
            studio.edit_master_db(
                db,
                (master.dragged() || master.drag_stopped())
                    .then_some(waverust_core::history::Gesture::Master),
            );
        }
        if master.drag_stopped() || (master.changed() && !master.dragged()) {
            studio.persist_preferences();
        }
        let prefs = &mut studio.preferences;
        row(ui, "Output device", |ui, id| {
            let caption = prefs
                .output_device
                .as_deref()
                .unwrap_or("System default")
                .to_owned();
            choice(ui, id, caption, |ui| {
                changed |= ui
                    .selectable_value(&mut prefs.output_device, None, "System default")
                    .changed();
                match waverust_audio::Output::devices() {
                    Ok(devices) => {
                        for name in devices {
                            changed |= ui
                                .selectable_value(
                                    &mut prefs.output_device,
                                    Some(name.clone()),
                                    name,
                                )
                                .changed();
                        }
                    }
                    Err(error) => {
                        ui.label(error.to_string());
                    }
                }
            });
        });
        row(ui, "Buffer size", |ui, id| {
            let caption = prefs.audio_buffer_frames.map_or_else(
                || "System default".into(),
                |frames| format!("{frames} frames"),
            );
            choice(ui, id, caption, |ui| {
                changed |= ui
                    .selectable_value(&mut prefs.audio_buffer_frames, None, "System default")
                    .changed();
                for frames in [64, 128, 256, 512, 1024, 2048, 4096] {
                    changed |= ui
                        .selectable_value(
                            &mut prefs.audio_buffer_frames,
                            Some(frames),
                            format!("{frames} frames"),
                        )
                        .changed();
                }
            });
        });
        if row(ui, "Audio cache in RAM", |ui, id| {
            ui.add(
                egui::DragValue::new(&mut prefs.audio_cache_mib)
                    .range(1..=256)
                    .suffix(" MiB"),
            )
            .labelled_by(id)
            .changed()
        }) {
            waverust_core::set_audio_cache_mib(prefs.audio_cache_mib);
            changed = true;
        }
        changed |= toggle(ui, palette, "Loop playback", &mut prefs.loop_playback);
    });
    changed
}

fn export(ui: &mut Ui, studio: &mut Studio, palette: &Palette) {
    form(ui, "export_settings", |ui| {
        row(ui, "Format", |ui, id| {
            choice(ui, id, studio.export_format.label(), |ui| {
                for format in [ExportFormat::Wav, ExportFormat::Mp3] {
                    ui.selectable_value(&mut studio.export_format, format, format.label());
                }
            });
        });
        row(ui, "Tracks", |ui, id| {
            choice(ui, id, studio.export_scope.label(), |ui| {
                for scope in [
                    ExportScope::Mix,
                    ExportScope::AllTracks,
                    ExportScope::SelectedTracks,
                ] {
                    ui.selectable_value(&mut studio.export_scope, scope, scope.label());
                }
            });
        });
        let format = studio.export_format;
        let options = &mut studio.wav_options;
        let sample_rate = |rate| format!("{:.1} kHz", f64::from(rate) / 1000.0);
        let rates: &[u32] = if format == ExportFormat::Wav {
            &[44_100, 48_000, 88_200, 96_000]
        } else {
            &[44_100, 48_000]
        };
        row(ui, "Sample rate", |ui, id| {
            choice(
                ui,
                id,
                sample_rate(format.sample_rate(options.sample_rate)),
                |ui| {
                    for &rate in rates {
                        if ui
                            .selectable_label(
                                format.sample_rate(options.sample_rate) == rate,
                                sample_rate(rate),
                            )
                            .clicked()
                        {
                            options.sample_rate = rate;
                        }
                    }
                },
            );
        });
        if format == ExportFormat::Wav {
            let encodings = [
                (WavEncoding::Pcm16, "16-bit PCM"),
                (WavEncoding::Pcm24, "24-bit PCM"),
                (WavEncoding::Float32, "32-bit float"),
            ];
            row(ui, "WAV encoding", |ui, id| {
                let caption = encodings
                    .iter()
                    .find(|(encoding, _)| *encoding == options.encoding)
                    .map_or("", |(_, label)| *label);
                choice(ui, id, caption, |ui| {
                    for (value, label) in encodings {
                        ui.selectable_value(&mut options.encoding, value, label);
                    }
                });
            });
            row(ui, "Dither integer PCM", |ui, id| {
                ui.add_enabled_ui(options.encoding != WavEncoding::Float32, |ui| {
                    checkbox(ui, palette, &mut options.dither, "").labelled_by(id);
                });
            });
        } else {
            row(ui, "MP3 bitrate", |ui, _| ui.label("320 kb/s"));
        }
        toggle(ui, palette, "Export mono", &mut options.mono);
        row(ui, "Auto export level", |ui, id| {
            checkbox(ui, palette, &mut studio.export_auto_level, "")
                .labelled_by(id)
                .on_hover_text("Adjusts each file’s level, with up to 6 dB of boost and at least 2 dB of sample-peak headroom before encoding.");
        });
        toggle(
            ui,
            palette,
            "Selected time range only",
            &mut studio.export_selected_range,
        );
    });
    if studio.export_scope == ExportScope::SelectedTracks {
        ui.separator();
        for (index, track) in studio.session.tracks.iter().enumerate() {
            let mut selected = studio.export_tracks.contains(&track.id);
            let name = format!("{}. {}", index + 1, track.name);
            if checkbox(ui, palette, &mut selected, &name).changed() {
                if selected {
                    studio.export_tracks.insert(track.id);
                } else {
                    studio.export_tracks.remove(&track.id);
                }
            }
        }
    }
}

fn appearance(ui: &mut Ui, studio: &mut Studio, palette: &Palette) -> bool {
    let mut changed = false;
    let prefs = &mut studio.preferences;
    form(ui, "appearance_settings", |ui| {
        row(ui, "Theme", |ui, _| {
            if let Some(dark) =
                segmented_pair(ui, palette, "Light", "Dark", prefs.theme == Theme::Dark)
            {
                prefs.theme = if dark { Theme::Dark } else { Theme::Light };
                changed = true;
            }
        });
        changed |= toggle(ui, palette, "Interface animations", &mut prefs.animations);
        let colors = prefs.colors_mut();
        for (label, value) in [
            ("Accent", &mut colors.accent),
            ("Timeline background", &mut colors.background),
            ("Beat grid", &mut colors.grid),
            ("Playhead", &mut colors.playhead),
        ] {
            changed |= row(ui, label, |ui, id| {
                ui.color_edit_button_srgb(value).labelled_by(id).changed()
            });
        }
    });
    if ui.button("Reset theme colors").clicked() {
        *prefs.colors_mut() = prefs.theme.colors();
        changed = true;
    }
    changed
}

fn keyboard(ui: &mut Ui, studio: &mut Studio) -> bool {
    let mut changed = ui.button("Restore defaults").clicked();
    if changed {
        studio.preferences.shortcuts = Preferences::default().shortcuts;
        studio.binding = None;
    }
    ui.label("Click a binding, then press the shortcut you want to use.");
    egui::Grid::new("shortcut_settings")
        .num_columns(3)
        .spacing(egui::vec2(16.0, 6.0))
        .striped(true)
        .show(ui, |ui| {
            ui.strong("Action");
            ui.strong("Binding");
            ui.end_row();
            for action in Action::ALL {
                let action_label = ui.label(action.label());
                let label = if studio.binding == Some(action) {
                    "Press keys…".into()
                } else {
                    studio.preferences.shortcuts.get(&action).map_or_else(
                        || "Unassigned".into(),
                        |binding| shortcuts::format_binding(ui.ctx(), binding),
                    )
                };
                if ui
                    .button(RichText::new(label).monospace())
                    .labelled_by(action_label.id)
                    .clicked()
                {
                    studio.binding = Some(action);
                }
                if ui
                    .add_enabled(
                        studio.preferences.shortcuts.contains_key(&action),
                        egui::Button::new("Clear"),
                    )
                    .clicked()
                {
                    studio.preferences.shortcuts.remove(&action);
                    studio.binding = None;
                    changed = true;
                }
                ui.end_row();
            }
        });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use waverust_core::Preferences;

    #[test]
    fn each_page_renders_its_controls_at_the_minimum_window_size() {
        let ctx = Context::default();
        let mut preferences = Preferences::default();
        preferences.animations = false;
        let mut studio = Studio::with_preferences(preferences);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(950.0, 600.0),
            )),
            ..Default::default()
        };
        let page_id = egui::Id::new("settings_page");
        for (page, label) in [
            (Page::General, "Undo / redo steps"),
            (Page::Audio, "Output device"),
            (Page::Export, "WAV encoding"),
            (Page::Appearance, "Interface animations"),
            (Page::Shortcuts, "Restore defaults"),
        ] {
            studio.settings = true;
            ctx.data_mut(|data| data.insert_temp(page_id, page));
            let _ = ctx.run(input(), |ctx| settings_panel(&mut studio, ctx));
            let frame = ctx.run(input(), |ctx| settings_panel(&mut studio, ctx));
            assert!(frame.shapes.iter().any(|item| matches!(&item.shape, egui::Shape::Text(text) if text.galley.text() == label)), "{label}");
        }
    }
}
