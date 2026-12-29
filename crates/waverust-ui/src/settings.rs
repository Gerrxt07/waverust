use crate::{
    shortcuts,
    theme::Palette,
    widgets::{checkbox, control_feedback, fader},
};
use eframe::egui::{self, Context, RichText, Ui};
use waverust_app::{ExportScope, Studio};
use waverust_core::{Action, Language, Preferences, Theme, ZoomAnchor};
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
    const ALL: [Self; 5] = [
        Self::General,
        Self::Audio,
        Self::Export,
        Self::Appearance,
        Self::Shortcuts,
    ];

    fn title(self, lang: Language) -> &'static str {
        match self {
            Self::General => lang.text("General", "Allgemein"),
            Self::Audio => "Audio",
            Self::Export => "Export",
            Self::Appearance => lang.text("Appearance", "Darstellung"),
            Self::Shortcuts => lang.text("Shortcuts", "Tastatur"),
        }
    }

    fn description(self, lang: Language) -> &'static str {
        match self {
            Self::General => lang.text(
                "Editor behavior, language and project recovery.",
                "Editor, Sprache und Wiederherstellung von Projekten.",
            ),
            Self::Audio => lang.text(
                "Choose how WaveRust plays audio on this computer.",
                "Lege fest, wie WaveRust Audio auf diesem Gerät wiedergibt.",
            ),
            Self::Export => lang.text(
                "Set the format and the tracks for the next export.",
                "Wähle Format und Spuren für den nächsten Export.",
            ),
            Self::Appearance => lang.text(
                "Choose a theme and adjust its timeline colors.",
                "Wähle ein Farbthema und passe seine Timeline-Farben an.",
            ),
            Self::Shortcuts => lang.text(
                "Review and change key bindings by category.",
                "Prüfe und ändere Tastenkürzel nach Kategorie.",
            ),
        }
    }
}

pub fn settings_panel(studio: &mut Studio, ctx: &Context) {
    let palette = Palette::new(&studio.preferences);
    let lang = studio.preferences.language;
    let playback = (
        studio.preferences.output_device.clone(),
        studio.preferences.audio_buffer_frames,
        studio.preferences.loop_playback,
    );
    let crossfade = studio.preferences.auto_crossfade;
    let mut open = studio.settings;
    let mut changed = false;
    let page_id = egui::Id::new("settings_page");
    let mut page = ctx
        .data(|data| data.get_temp::<Page>(page_id))
        .unwrap_or_default();
    let height = (ctx.screen_rect().height() - 150.0).clamp(240.0, 620.0);
    egui::Window::new(lang.text("Settings", "Einstellungen"))
        .id(egui::Id::new("settings_window"))
        .fade_in(studio.preferences.animations)
        .fade_out(studio.preferences.animations)
        .open(&mut open)
        .collapsible(false)
        .default_pos(ctx.screen_rect().center() - egui::vec2(375.0, height / 2.0 + 26.0))
        .default_width(735.0)
        .min_width(700.0)
        .show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                egui::Frame::new()
                    .fill(palette.recessed)
                    .corner_radius(6)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(135.0);
                        ui.set_min_height(height);
                        ui.vertical(|ui| {
                            for value in Page::ALL {
                                let tab = ui.add_sized(
                                    [135.0, 32.0],
                                    egui::Button::selectable(page == value, value.title(lang)),
                                );
                                control_feedback(ui, &tab, palette.accent);
                                if tab.clicked() && page != value {
                                    page = value;
                                    studio.binding = None;
                                }
                            }
                        });
                    });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(page.title(lang)).size(23.0).strong());
                    ui.label(RichText::new(page.description(lang)).color(palette.muted));
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .id_salt(page as u8)
                        .max_height(height - 56.0)
                        .auto_shrink([false, false])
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
            });
        });
    ctx.data_mut(|data| data.insert_temp(page_id, page));
    studio.settings = open;
    if !open {
        studio.binding = None;
    }
    if changed {
        studio.persist_preferences();
        let prefs = &studio.preferences;
        if playback.0 != prefs.output_device
            || playback.1 != prefs.audio_buffer_frames
            || playback.2 != prefs.loop_playback
        {
            studio.update_mix();
        } else if crossfade != prefs.auto_crossfade {
            studio.refresh_playing_mix();
        }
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

fn section(ui: &mut Ui, palette: &Palette, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(palette.chrome)
        .stroke(egui::Stroke::new(1.0_f32, palette.hairline))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.heading(title);
            ui.separator();
            body(ui);
        });
}

fn setting<R>(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    description: &str,
    control: impl FnOnce(&mut Ui, egui::Id) -> R,
) -> R {
    ui.horizontal_top(|ui| {
        let width = (ui.available_width() - 186.0).max(170.0);
        let id = ui
            .allocate_ui_with_layout(
                egui::vec2(width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(width);
                    let label = ui.label(RichText::new(title).strong().color(palette.text));
                    ui.label(RichText::new(description).size(11.0).color(palette.muted));
                    label.id
                },
            )
            .inner;
        ui.allocate_ui_with_layout(
            egui::vec2(176.0, 26.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| control(ui, id),
        )
        .inner
    })
    .inner
}

fn described_toggle(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    details: &str,
    value: &mut bool,
) -> bool {
    setting(ui, palette, title, details, |ui, id| {
        checkbox(ui, palette, value, "").labelled_by(id).changed()
    })
}

fn general(ui: &mut Ui, studio: &mut Studio, palette: &Palette) -> bool {
    let lang = studio.preferences.language;
    let t = |en, de| lang.text(en, de);
    let mut changed = false;
    section(ui, palette, t("Language", "Sprache"), |ui| {
        setting(
            ui,
            palette,
            t("Interface language", "Sprache der Oberfläche"),
            t(
                "Switch between English and German.",
                "Wechsle zwischen Englisch und Deutsch.",
            ),
            |ui, id| {
                let selected = match lang {
                    Language::English => "English",
                    Language::German => "Deutsch",
                };
                choice(ui, id, selected, |ui| {
                    changed |= ui
                        .selectable_value(
                            &mut studio.preferences.language,
                            Language::English,
                            "English",
                        )
                        .changed();
                    changed |= ui
                        .selectable_value(
                            &mut studio.preferences.language,
                            Language::German,
                            "Deutsch",
                        )
                        .changed();
                });
            },
        );
    });
    section(ui, palette, t("Editing", "Bearbeitung"), |ui| {
        let mut limit = studio.preferences.history_limit;
        if setting(
            ui,
            palette,
            t("Undo / redo steps", "Schritte für Rückgängig / Wiederholen"),
            t(
                "Number of edits kept in history. Zero disables undo.",
                "Anzahl gespeicherter Änderungen. Null schaltet Rückgängig aus.",
            ),
            |ui, id| {
                ui.add(egui::DragValue::new(&mut limit).range(0..=256))
                    .labelled_by(id)
                    .changed()
            },
        ) {
            studio.set_history_limit(limit);
            changed = true;
        }
        let prefs = &mut studio.preferences;
        setting(
            ui,
            palette,
            t("Zoom around", "Zoom-Bezugspunkt"),
            t(
                "Keeps this point in place when you zoom with the wheel.",
                "Hält diesen Punkt beim Zoomen mit dem Mausrad fest.",
            ),
            |ui, id| {
                let options = [
                    (ZoomAnchor::Playhead, t("Playhead", "Abspielkopf")),
                    (ZoomAnchor::Pointer, t("Mouse pointer", "Mauszeiger")),
                ];
                let selected = match prefs.zoom_anchor {
                    ZoomAnchor::Playhead => options[0].1,
                    ZoomAnchor::Pointer => options[1].1,
                };
                choice(ui, id, selected, |ui| {
                    for (value, label) in options {
                        changed |= ui
                            .selectable_value(&mut prefs.zoom_anchor, value, label)
                            .changed();
                    }
                });
            },
        );
        for (title, details, value) in [
            (
                t("Allow clip overlaps", "Clip-Überlappungen erlauben"),
                t(
                    "Allow clips to overlap while dragging them.",
                    "Clips dürfen sich beim Ziehen überlappen.",
                ),
                &mut prefs.auto_overlap,
            ),
            (
                t("Automatic crossfades", "Automatische Überblendungen"),
                t(
                    "Fade overlapping clips on the same track into each other.",
                    "Blende überlappende Clips derselben Spur ineinander über.",
                ),
                &mut prefs.auto_crossfade,
            ),
            (
                t("Drag and drop", "Ziehen und Ablegen"),
                t(
                    "Move clips and import audio by dragging.",
                    "Verschiebe Clips und importiere Audio per Ziehen.",
                ),
                &mut prefs.drag_drop,
            ),
            (
                t(
                    "Cancel drops over track controls",
                    "Ablegen über Spurreglern abbrechen",
                ),
                t(
                    "Dropping an audio file on the left track list cancels the import.",
                    "Das Ablegen einer Audiodatei auf der linken Spurliste bricht den Import ab.",
                ),
                &mut prefs.cancel_drop_on_track_list,
            ),
            (
                t("Drag to reorder tracks", "Spuren durch Ziehen sortieren"),
                t(
                    "Drag a track header to move the track up or down.",
                    "Ziehe einen Spurkopf, um die Spur nach oben oder unten zu verschieben.",
                ),
                &mut prefs.track_reorder,
            ),
        ] {
            changed |= described_toggle(ui, palette, title, details, value);
        }
    });
    section(
        ui,
        palette,
        t("Timeline and import", "Timeline und Import"),
        |ui| {
            let prefs = &mut studio.preferences;
            for (title, details, value) in [
                (
                    t("Follow the playhead", "Abspielkopf folgen"),
                    t(
                        "Scroll the timeline as it plays until you scroll or zoom yourself.",
                        "Die Timeline folgt der Wiedergabe, bis du selbst scrollst oder zoomst.",
                    ),
                    &mut prefs.follow_playhead_on_play,
                ),
                (
                    t(
                        "Detect tempo on first import",
                        "Tempo beim ersten Import erkennen",
                    ),
                    t(
                        "Analyze the first clip added to an empty timeline.",
                        "Analysiere den ersten Clip einer leeren Timeline.",
                    ),
                    &mut prefs.detect_import_tempo,
                ),
            ] {
                changed |= described_toggle(ui, palette, title, details, value);
            }
        },
    );
    section(ui, palette, t("Stem separation", "Stem-Trennung"), |ui| {
        changed |= described_toggle(
            ui,
            palette,
            t("Single-track stems", "Stems als eine Spur anzeigen"),
            t(
                "Collapse each song’s stems under its original track. Expand the track to edit them.",
                "Klappe die Stems unter der Originalspur ein. Klappe die Spur auf, um die Stems zu bearbeiten.",
            ),
            &mut studio.preferences.single_track_stems,
        );
    });
    section(ui, palette, t("Project files", "Projektdateien"), |ui| {
        changed |= described_toggle(
            ui,
            palette,
            t("Recovery snapshots", "Wiederherstellungskopien"),
            t(
                "Keep a recovery copy while you edit.",
                "Lege während der Bearbeitung eine Kopie zur Wiederherstellung an.",
            ),
            &mut studio.preferences.autosave,
        );
        changed |= described_toggle(
            ui,
            palette,
            t("Keep previous save", "Vorherigen Speicherstand behalten"),
            t(
                "Keep the last saved project beside the current file as .wave.bak.",
                "Bewahre den letzten Speicherstand als .wave.bak neben dem Projekt auf.",
            ),
            &mut studio.preferences.project_backups,
        );
    });
    section(
        ui,
        palette,
        t("Updates and installation", "Updates und Installation"),
        |ui| {
            ui.label(t(
                "Check published releases. Updates keep projects and settings.",
                "Prüfe veröffentlichte Versionen. Updates erhalten Projekte und Einstellungen.",
            ));
            if ui
                .add_enabled(
                    studio.pending.is_none(),
                    egui::Button::new(t("Check for updates", "Nach Updates suchen")),
                )
                .clicked()
            {
                studio.check_updates();
            }
            if cfg!(windows)
                && ui
                    .button(t(
                        "Install / update WaveRust…",
                        "WaveRust installieren / aktualisieren…",
                    ))
                    .clicked()
            {
                let installed = std::env::current_exe()
                    .ok()
                    .and_then(|path| {
                        path.parent()
                            .map(|directory| directory.join("installed.txt").is_file())
                    })
                    .unwrap_or(false);
                studio.maintenance(if installed { "update" } else { "install" });
            }
        },
    );
    section(
        ui,
        palette,
        t("Optional features", "Optionale Funktionen"),
        |ui| {
            ui.label(t("Download tools are optional. Once installed they remain available offline; downloading songs still needs internet.", "Download-Werkzeuge sind optional. Nach der Installation bleiben sie offline verfügbar; Song-Downloads brauchen Internet."));
            if ui
                .button(t(
                    "Install download tools (about 70 MB)…",
                    "Download-Werkzeuge installieren (ca. 70 MB)…",
                ))
                .clicked()
            {
                studio.maintenance("tools");
            }
            if ui
                .button(t(
                    "Install stem runtime (large download)…",
                    "Stem-Laufzeit installieren (großer Download)…",
                ))
                .clicked()
            {
                studio.maintenance("stems");
            }
        },
    );
    changed
}

fn audio(ui: &mut Ui, studio: &mut Studio, palette: &Palette) -> bool {
    let lang = studio.preferences.language;
    let t = |en, de| lang.text(en, de);
    let mut changed = false;
    form(ui, "audio_settings", |ui| {
        let mut db = studio.preferences.master_db;
        let master = row(ui, t("Monitor volume", "Abhörlautstärke"), |ui, id| {
            fader(
                ui,
                true,
                egui::Slider::new(&mut db, -60.0..=0.0)
                    .step_by(1.0)
                    .suffix(" dB"),
            )
            .labelled_by(id)
            .on_hover_text(t(
                "Playback volume. The exported mix uses its own levels.",
                "Ändert die Wiedergabelautstärke. Der Export nutzt eigene Pegel.",
            ))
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
        let click = row(ui, t("Metronome", "Metronom"), |ui, id| {
            checkbox(ui, palette, &mut studio.preferences.metronome, "").labelled_by(id)
        });
        let level = row(
            ui,
            t("Metronome volume", "Metronomlautstärke"),
            |ui, id| {
                fader(
                    ui,
                    true,
                    egui::Slider::new(&mut studio.preferences.metronome_db, -60.0..=0.0)
                        .step_by(1.0)
                        .suffix(" dB"),
                )
                .labelled_by(id)
                .on_hover_text(t(
                    "Playback only. The click is excluded from exports.",
                    "Nur beim Abhören. Der Klick bleibt aus dem Export.",
                ))
            },
        );
        if click.changed() || level.changed() {
            studio.refresh_playing_mix();
            changed = true;
        }
        let prefs = &mut studio.preferences;
        row(ui, t("Output device", "Ausgabegerät"), |ui, id| {
            let caption = prefs
                .output_device
                .as_deref()
                .unwrap_or(t("System default", "Systemstandard"))
                .to_owned();
            choice(ui, id, caption, |ui| {
                changed |= ui
                    .selectable_value(
                        &mut prefs.output_device,
                        None,
                        t("System default", "Systemstandard"),
                    )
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
                        ui.label(t(
                            "Could not list audio devices.",
                            "Audiogeräte konnten nicht geladen werden.",
                        ))
                        .on_hover_text(error.to_string());
                    }
                }
            });
        });
        row(ui, t("Buffer size", "Puffergröße"), |ui, id| {
            let caption = prefs.audio_buffer_frames.map_or_else(
                || t("System default", "Systemstandard").into(),
                |frames| format!("{frames} {}", t("frames", "Samples")),
            );
            choice(ui, id, caption, |ui| {
                changed |= ui
                    .selectable_value(
                        &mut prefs.audio_buffer_frames,
                        None,
                        t("System default", "Systemstandard"),
                    )
                    .changed();
                for frames in [64, 128, 256, 512, 1024, 2048, 4096] {
                    changed |= ui
                        .selectable_value(
                            &mut prefs.audio_buffer_frames,
                            Some(frames),
                            format!("{frames} {}", t("frames", "Samples")),
                        )
                        .changed();
                }
            });
        });
        if row(
            ui,
            t("Audio cache in RAM", "Audio-Cache im RAM"),
            |ui, id| {
                ui.add(
                    egui::DragValue::new(&mut prefs.audio_cache_mib)
                        .range(1..=256)
                        .suffix(" MiB"),
                )
                .labelled_by(id)
                .changed()
            },
        ) {
            waverust_core::set_audio_cache_mib(prefs.audio_cache_mib);
            changed = true;
        }
        changed |= toggle(
            ui,
            palette,
            t("Loop playback", "Wiedergabe wiederholen"),
            &mut prefs.loop_playback,
        );
        changed |= toggle(
            ui,
            palette,
            t("Show stereo meter", "Stereo-Pegelanzeige anzeigen"),
            &mut prefs.show_playback_meter,
        );
    });
    changed
}

fn export(ui: &mut Ui, studio: &mut Studio, palette: &Palette) {
    let lang = studio.preferences.language;
    let t = |en, de| lang.text(en, de);
    let scope_label = |scope: ExportScope| match scope {
        ExportScope::Mix => t("Mix", "Mix"),
        ExportScope::AllTracks => t("All tracks separately", "Alle Spuren einzeln"),
        ExportScope::SelectedTracks => {
            t("Selected tracks separately", "Ausgewählte Spuren einzeln")
        }
    };
    form(ui, "export_settings", |ui| {
        row(ui, "Format", |ui, id| {
            choice(ui, id, studio.export_format.label(), |ui| {
                for format in [ExportFormat::Wav, ExportFormat::Mp3] {
                    ui.selectable_value(&mut studio.export_format, format, format.label());
                }
            });
        });
        row(ui, t("Tracks", "Spuren"), |ui, id| {
            choice(ui, id, scope_label(studio.export_scope), |ui| {
                for scope in [
                    ExportScope::Mix,
                    ExportScope::AllTracks,
                    ExportScope::SelectedTracks,
                ] {
                    ui.selectable_value(&mut studio.export_scope, scope, scope_label(scope));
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
        row(ui, t("Sample rate", "Abtastrate"), |ui, id| {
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
                (WavEncoding::Pcm16, t("16-bit PCM", "16-Bit PCM")),
                (WavEncoding::Pcm24, t("24-bit PCM", "24-Bit PCM")),
                (WavEncoding::Float32, t("32-bit float", "32-Bit Gleitkomma")),
            ];
            row(ui, t("WAV encoding", "WAV-Kodierung"), |ui, id| {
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
            row(
                ui,
                t("Dither integer PCM", "Dithering für Ganzzahl-PCM"),
                |ui, id| {
                    ui.add_enabled_ui(options.encoding != WavEncoding::Float32, |ui| {
                        checkbox(ui, palette, &mut options.dither, "").labelled_by(id);
                    });
                },
            );
        } else {
            row(ui, t("MP3 bitrate", "MP3-Bitrate"), |ui, _| {
                ui.label("320 kb/s")
            });
        }
        toggle(
            ui,
            palette,
            t("Export mono", "Mono exportieren"),
            &mut options.mono,
        );
        row(
            ui,
            t("Auto export level", "Automatischer Exportpegel"),
            |ui, id| {
                checkbox(ui, palette, &mut studio.export_auto_level, "")
                .labelled_by(id)
                .on_hover_text(t("Adjusts each file’s level, with up to 6 dB of boost and at least 2 dB of sample-peak headroom before encoding.", "Passt jede Datei an. Maximal 6 dB Anhebung, mindestens 2 dB Abstand zur Spitzenpegelgrenze."));
            },
        );
        toggle(
            ui,
            palette,
            t(
                "Selected time range only",
                "Nur gewählten Zeitbereich exportieren",
            ),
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
    let prefs = &mut studio.preferences;
    let lang = prefs.language;
    let t = |en, de| lang.text(en, de);
    let mut changed = false;
    section(ui, palette, t("Color themes", "Farbthemen"), |ui| {
        ui.horizontal_wrapped(|ui| {
            for theme in Theme::ALL {
                let name = match theme {
                    Theme::Light => t("Light", "Hell"),
                    Theme::Dark => t("Dark", "Dunkel"),
                    Theme::Midnight => t("Midnight", "Mitternacht"),
                    Theme::Forest => t("Forest", "Wald"),
                    Theme::Sand => "Sand",
                };
                let colors = theme.colors();
                let button = ui.add_sized(
                    [92.0, 44.0],
                    egui::Button::selectable(prefs.theme == theme, name),
                );
                let start = button.rect.center_bottom() + egui::vec2(-26.0, -9.0);
                for (i, rgb) in [colors.background, colors.accent, colors.playhead]
                    .into_iter()
                    .enumerate()
                {
                    let rect = egui::Rect::from_min_size(
                        start + egui::vec2(i as f32 * 18.0, 0.0),
                        egui::vec2(16.0, 4.0),
                    );
                    ui.painter().rect_filled(rect, 1, crate::theme::color(rgb));
                }
                if button.clicked() && prefs.theme != theme {
                    prefs.theme = theme;
                    changed = true;
                }
            }
        });
    });
    section(ui, palette, t("Timeline colors", "Timeline-Farben"), |ui| {
        let mut colors = prefs.colors();
        let mut recolored = false;
        form(ui, "appearance_colors", |ui| {
            for (label, value) in [
                (t("Accent", "Akzentfarbe"), &mut colors.accent),
                (
                    t("Timeline background", "Timeline-Hintergrund"),
                    &mut colors.background,
                ),
                (t("Beat grid", "Taktraster"), &mut colors.grid),
                (t("Playhead", "Abspielkopf"), &mut colors.playhead),
            ] {
                recolored |= row(ui, label, |ui, id| {
                    ui.color_edit_button_srgb(value).labelled_by(id).changed()
                });
            }
        });
        if ui
            .button(t("Reset theme colors", "Themenfarben zurücksetzen"))
            .clicked()
        {
            colors = prefs.theme.colors();
            recolored = true;
        }
        if recolored {
            *prefs.colors_mut() = colors;
            changed = true;
        }
    });
    section(ui, palette, t("Display", "Anzeige"), |ui| {
        changed |= described_toggle(
            ui,
            palette,
            t("Interface animations", "Oberflächenanimationen"),
            t(
                "Animate menus, buttons and editor transitions.",
                "Animiere Menüs, Schaltflächen und Übergänge im Editor.",
            ),
            &mut prefs.animations,
        );
        changed |= described_toggle(
            ui,
            palette,
            t("Show beat grid in tracks", "Taktraster in Spuren anzeigen"),
            t(
                "Show beat lines behind clips. The ruler and snapping stay available.",
                "Zeige Taktrasterlinien hinter Clips. Lineal und Einrasten bleiben verfügbar.",
            ),
            &mut prefs.show_beat_grid,
        );
    });
    changed
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Category {
    #[default]
    Project,
    Editing,
    Playback,
    Tracks,
    View,
}

impl Category {
    const ALL: [Self; 5] = [
        Self::Project,
        Self::Editing,
        Self::Playback,
        Self::Tracks,
        Self::View,
    ];

    fn title(self, lang: Language) -> &'static str {
        match self {
            Self::Project => lang.text("Project", "Projekt"),
            Self::Editing => lang.text("Editing", "Bearbeitung"),
            Self::Playback => lang.text("Playback", "Wiedergabe"),
            Self::Tracks => lang.text("Tracks", "Spuren"),
            Self::View => lang.text("View & analysis", "Ansicht & Analyse"),
        }
    }

    fn of(action: Action) -> Self {
        use Action::*;
        match action {
            Import | Open | OpenRelink | Recover | Save | SaveAs | SavePortable | Export | New => {
                Self::Project
            }
            Play | Stop => Self::Playback,
            AddTrack | RemoveTrack => Self::Tracks,
            Analyze | Spectrogram | Settings | ZoomIn | ZoomOut | ZoomFit => Self::View,
            Split | MergeClips | SeparateStems | SampleBuilder | TrimStart | TrimEnd | Delete
            | Copy | Paste | Duplicate | Undo | Redo | SetBeat | Snap | Cut | Crop
            | RippleDelete | ClearRange | RangeTool | NudgeLeft | NudgeRight | NudgeBack
            | NudgeForward => Self::Editing,
        }
    }
}

pub(crate) fn action_label(action: Action, lang: Language) -> &'static str {
    if lang == Language::English {
        return action.label();
    }
    use Action::*;
    match action {
        Import => "Audio importieren",
        Open => "Projekt öffnen",
        OpenRelink => "Öffnen und Audio neu verknüpfen",
        Recover => "Letzte Sicherung wiederherstellen",
        Save => "Projekt speichern",
        SaveAs => "Projekt speichern unter",
        SavePortable => "Portable Kopie speichern",
        Export => "Audio exportieren…",
        New => "Neues Projekt",
        Play => "Wiedergabe / Pause",
        Stop => "Stopp / Zum Anfang",
        AddTrack => "Spur hinzufügen",
        RemoveTrack => "Spur entfernen",
        Split => "Am Abspielkopf teilen",
        MergeClips => "Clips verbinden",
        SeparateStems => "In Stems aufteilen",
        SampleBuilder => "Sample-Baukasten…",
        TrimStart => "Anfang bis zum Abspielkopf kürzen",
        TrimEnd => "Ende bis zum Abspielkopf kürzen",
        Delete => "Clip löschen",
        Copy => "Clip kopieren",
        Paste => "Clip einfügen",
        Duplicate => "Clip duplizieren",
        Undo => "Rückgängig",
        Redo => "Wiederholen",
        Analyze => "Tempo erkennen",
        Spectrogram => "Quell-Spektrogramm",
        SetBeat => "Schlag am Abspielkopf setzen",
        Snap => "Einrasten umschalten",
        Settings => "Einstellungen",
        ZoomIn => "Hineinzoomen",
        ZoomOut => "Herauszoomen",
        ZoomFit => "Auswahl oder Projekt einpassen",
        Cut => "Auswahl ausschneiden",
        Crop => "Gewählten Bereich behalten",
        RippleDelete => "Bereich löschen und Lücke schließen",
        ClearRange => "Zeitauswahl aufheben",
        RangeTool => "Verschieben / Auswählen umschalten",
        NudgeLeft => "1 ms nach links",
        NudgeRight => "1 ms nach rechts",
        NudgeBack => "10 ms nach links",
        NudgeForward => "10 ms nach rechts",
    }
}

fn keyboard(ui: &mut Ui, studio: &mut Studio) -> bool {
    let lang = studio.preferences.language;
    let t = |en, de| lang.text(en, de);
    let key = ui.id().with("shortcut_category");
    let mut category = ui
        .data(|data| data.get_temp::<Category>(key))
        .unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        for value in Category::ALL {
            if ui
                .selectable_value(&mut category, value, value.title(lang))
                .changed()
            {
                studio.binding = None;
            }
        }
    });
    ui.data_mut(|data| data.insert_temp(key, category));
    ui.label(t(
        "Click a binding, then press the shortcut you want to use.",
        "Klicke auf eine Belegung und drücke die gewünschte Tastenkombination.",
    ));
    let mut changed = ui
        .button(t(
            "Restore all defaults",
            "Alle Standardwerte wiederherstellen",
        ))
        .clicked();
    if changed {
        studio.preferences.shortcuts = Preferences::default().shortcuts;
        studio.binding = None;
    }
    ui.separator();
    egui::Grid::new(("shortcut_settings", category as u8))
        .num_columns(3)
        .spacing(egui::vec2(12.0, 6.0))
        .striped(true)
        .show(ui, |ui| {
            ui.strong(t("Action", "Aktion"));
            ui.strong(t("Binding", "Belegung"));
            ui.label("");
            ui.end_row();
            for action in Action::ALL
                .into_iter()
                .filter(|&action| Category::of(action) == category)
            {
                let action_label = ui.label(action_label(action, lang));
                let label = if studio.binding == Some(action) {
                    t("Press keys…", "Tasten drücken…").into()
                } else {
                    studio.preferences.shortcuts.get(&action).map_or_else(
                        || t("Unassigned", "Nicht belegt").into(),
                        |binding| {
                            let name = shortcuts::format_binding(ui.ctx(), binding);
                            if lang == Language::German {
                                name.replace("Space", "Leertaste")
                                    .replace("Home", "Pos1")
                                    .replace("Delete", "Entf")
                                    .replace("Escape", "Esc")
                                    .replace("Shift", "Umschalt")
                                    .replace("Ctrl", "Strg")
                            } else {
                                name
                            }
                        },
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
                        egui::Button::new(t("Clear", "Löschen")),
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

    #[test]
    fn settings_controls_align_for_short_and_long_descriptions() {
        let ctx = Context::default();
        let palette = Palette::new(&Preferences::default());
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(550.0);
                let mut right_edges = Vec::new();
                for (title, description, mut checked) in [
                    ("Drag and drop", "Move clips by dragging.", true),
                    ("Ablegen über Spurreglern abbrechen", "Das Ablegen einer Audiodatei auf der linken Spurliste bricht den Import ab.", false),
                ] {
                    let response = setting(ui, &palette, title, description, |ui, id| {
                        checkbox(ui, &palette, &mut checked, "").labelled_by(id)
                    });
                    right_edges.push(response.rect.right());
                }
                assert_eq!(right_edges[0], right_edges[1]);
            });
        });
    }

    #[test]
    fn each_page_renders_in_both_languages_at_the_minimum_window_size() {
        for (language, expected) in [
            (
                Language::English,
                [
                    "Undo / redo steps",
                    "Output device",
                    "WAV encoding",
                    "Interface animations",
                    "Restore all defaults",
                ],
            ),
            (
                Language::German,
                [
                    "Schritte für Rückgängig / Wiederholen",
                    "Ausgabegerät",
                    "WAV-Kodierung",
                    "Oberflächenanimationen",
                    "Alle Standardwerte wiederherstellen",
                ],
            ),
        ] {
            let ctx = Context::default();
            let mut preferences = Preferences::default();
            preferences.animations = false;
            preferences.language = language;
            let mut studio = Studio::with_preferences(preferences);
            let input = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(950.0, 600.0),
                )),
                ..Default::default()
            };
            let page_id = egui::Id::new("settings_page");
            for (page, label) in Page::ALL.into_iter().zip(expected) {
                studio.settings = true;
                ctx.data_mut(|data| data.insert_temp(page_id, page));
                let _ = ctx.run(input(), |ctx| settings_panel(&mut studio, ctx));
                let frame = ctx.run(input(), |ctx| settings_panel(&mut studio, ctx));
                let top = |label| {
                    frame.shapes.iter().find_map(|item| match &item.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos.y),
                        _ => None,
                    })
                };
                let control = top(label).unwrap_or_else(|| panic!("Missing control: {label}"));
                if page == Page::General {
                    let language_row =
                        top(language.text("Interface language", "Sprache der Oberfläche"))
                            .expect("Missing language control");
                    let heading = top(page.title(language)).expect("Missing page heading");
                    assert!(
                        language_row - heading < 125.0,
                        "{language:?}: heading {heading}, language row {language_row}"
                    );
                    assert!(
                        control - language_row < 110.0,
                        "{language:?}: language row {language_row}, editing row {control}"
                    );
                }
            }
        }
    }
}
