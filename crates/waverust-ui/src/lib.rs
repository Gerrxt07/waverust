mod clip_name;
mod daw;
pub mod dialogs;
mod effects;
pub mod file_drop;
mod locale;
mod sample_builder;
pub mod settings;
pub mod shortcuts;
mod spectrogram;
pub mod theme;
pub mod timeline;
pub mod toolbar;
mod vst;
pub mod widgets;

use dialogs::RfdDialogs;
use eframe::egui::{self, Context, Frame, Margin};
use file_drop::FileDrop;
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::{MOTION_SECONDS, Palette};

const SPLASH_DURATION: Duration = Duration::from_millis(650);
use waverust_app::{RepaintNotifier, Studio};

struct EguiNotifier(Context);

impl RepaintNotifier for EguiNotifier {
    fn notify(&self) {
        self.0.request_repaint();
    }
}

pub struct WaveRustApp {
    pub studio: Studio,
    logo: Option<egui::TextureHandle>,
    splash_until: Option<Instant>,
    editor_opened_at: Option<Instant>,
    dialogs: RfdDialogs,
    spectrogram: spectrogram::SpectrogramView,
    sample_builder: sample_builder::SampleBuilder,
}

impl WaveRustApp {
    pub fn new(ctx: &Context) -> Self {
        let notifier = Arc::new(EguiNotifier(ctx.clone()));
        let mut studio = Studio::new(notifier);
        if studio.preferences.daw_mode && !studio.preferences.sample_folders.is_empty() {
            studio.scan_samples();
        }
        let logo =
            eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/waverust.png"))
                .ok()
                .map(|icon| {
                    ctx.load_texture(
                        "WaveRust",
                        egui::ColorImage::from_rgba_unmultiplied(
                            [icon.width as usize, icon.height as usize],
                            &icon.rgba,
                        ),
                        egui::TextureOptions::LINEAR,
                    )
                });
        Self {
            studio,
            logo,
            splash_until: Some(Instant::now() + SPLASH_DURATION),
            editor_opened_at: None,
            dialogs: RfdDialogs::default(),
            spectrogram: Default::default(),
            sample_builder: Default::default(),
        }
    }

    fn show_splash(&mut self, ctx: &Context, dismiss: bool) -> bool {
        let Some(until) = self.splash_until else {
            return false;
        };
        let remaining = until.saturating_duration_since(Instant::now());
        let motion = self.studio.preferences.animations;
        if dismiss || remaining.is_zero() {
            self.splash_until = None;
            self.editor_opened_at = (motion && !dismiss).then(Instant::now);
            return false;
        }
        ctx.request_repaint_after(remaining);
        let age = SPLASH_DURATION.saturating_sub(remaining).as_secs_f32();
        let entrance = if motion {
            (age / MOTION_SECONDS).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let opacity = egui::emath::easing::quadratic_out(entrance);
        if entrance < 1.0 {
            ctx.request_repaint();
        }
        let (background, foreground) = if self.studio.preferences.theme.is_dark() {
            (
                egui::Color32::from_rgb(27, 26, 25),
                egui::Color32::from_rgb(255, 244, 229),
            )
        } else {
            (
                egui::Color32::from_rgb(255, 244, 229),
                egui::Color32::from_rgb(27, 26, 25),
            )
        };
        egui::CentralPanel::default()
            .frame(Frame::new().fill(background).inner_margin(Margin::same(0)))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    let logo_height = if self.logo.is_some() { 136.0 } else { 0.0 };
                    ui.add_space(
                        ((ui.available_height() - logo_height - 44.0) / 2.0).max(0.0)
                            + 8.0 * (1.0 - opacity),
                    );
                    ui.multiply_opacity(opacity);
                    if let Some(logo) = &self.logo {
                        ui.image((logo.id(), egui::vec2(128.0, 128.0)));
                        ui.add_space(8.0);
                    }
                    ui.label(
                        egui::RichText::new("WaveRust")
                            .size(34.0)
                            .strong()
                            .color(foreground),
                    );
                });
            });
        true
    }
}

impl eframe::App for WaveRustApp {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        locale::set(ctx, self.studio.preferences.language);
        self.dialogs.0 = self.studio.preferences.language;
        self.studio.poll();
        self.studio.autosave();

        if self.studio.playing || self.studio.pending.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.studio.allow_discard(&self.dialogs)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let dropped = FileDrop::read(ctx);
        let input = ctx.input(|i| {
            i.pointer.any_pressed()
                || i.events
                    .iter()
                    .any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))
        });
        if self.show_splash(ctx, dropped.is_some() || input) {
            return;
        }

        let mut command = None;
        if let Some(action) = self.studio.binding {
            if let Some(key) = shortcuts::pressed(ctx) {
                self.studio.apply_binding(action, key);
            }
        } else {
            command = shortcuts::editor_action(ctx, &self.studio.preferences.shortcuts);
        }

        let palette = Palette::new(&self.studio.preferences);
        if ctx.style().visuals.dark_mode != palette.dark {
            let frame_theme = if palette.dark {
                egui::SystemTheme::Dark
            } else {
                egui::SystemTheme::Light
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(frame_theme));
        }
        let motion = self.studio.preferences.animations;
        palette.apply(ctx, motion);
        let editor_opacity = if let Some(started) = self.editor_opened_at {
            let progress = started.elapsed().as_secs_f32() / MOTION_SECONDS;
            if motion && progress < 1.0 {
                ctx.request_repaint();
                0.72 + 0.28 * egui::emath::easing::quadratic_out(progress)
            } else {
                self.editor_opened_at = None;
                1.0
            }
        } else {
            1.0
        };

        toolbar::command_bars(
            &mut self.studio,
            self.logo.as_ref(),
            ctx,
            &palette,
            &mut command,
        );
        if let Some(export) = &self.studio.export_warning {
            let peak = 20.0 * export.peak().log10();
            let mut decision = None;
            egui::Window::new(locale::translate(
                self.studio.preferences.language,
                "Export clipping",
            ))
            .id(egui::Id::new("export_clipping"))
            .fade_in(motion)
            .fade_out(motion)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(match self.studio.preferences.language {
                    waverust_core::Language::German => format!(
                        "Spitzenpegel {peak:+.1} dBFS. Audio über 0 dBFS wird abgeschnitten."
                    ),
                    _ => format!("Peak {peak:+.1} dBFS. Audio clips above 0 dBFS."),
                });
                ui.horizontal(|ui| {
                    if ui.button(locale::text(ui, "Cancel")).clicked() {
                        decision = Some(false);
                    }
                    if ui.button(locale::text(ui, "Export anyway")).clicked() {
                        decision = Some(true);
                    }
                });
            });
            if let Some(confirm) = decision {
                self.studio.finish_export(confirm);
            }
        }
        if let Some(delay) = self.studio.autosave_delay() {
            ctx.request_repaint_after(delay);
        }
        toolbar::status_bar(&self.studio, ctx, &palette);
        daw::workspace_switch(ctx, &mut self.studio);
        daw::library(ctx, &mut self.studio);

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.canvas)
                    .inner_margin(Margin::same(0)),
            )
            .show(ctx, |ui| {
                ui.multiply_opacity(editor_opacity);
                if self.studio.preferences.daw_mode {
                    daw::arrangement(ui, &mut self.studio);
                } else {
                    timeline::arrangement(&mut self.studio, ui, &mut command, dropped);
                }
            });

        effects::show(ctx, &mut self.studio);
        self.sample_builder
            .show(ctx, &mut self.studio, &self.dialogs);
        self.spectrogram
            .show(ctx, &mut self.studio.spectrogram, motion);
        if self.studio.settings {
            settings::settings_panel(&mut self.studio, ctx);
        }
        if let Some(action) = command {
            use waverust_core::Action;
            if matches!(
                action,
                Action::New | Action::Open | Action::OpenRelink | Action::Recover
            ) {
                effects::close(ctx);
            }
            if action == Action::SampleBuilder {
                self.sample_builder.toggle(&mut self.studio);
            } else {
                if matches!(
                    action,
                    Action::New | Action::Open | Action::OpenRelink | Action::Recover
                ) {
                    self.sample_builder.close(&mut self.studio);
                    ctx.data_mut(|data| {
                        data.remove::<std::collections::BTreeSet<waverust_core::TrackId>>(
                            egui::Id::new("expanded_stem_tracks"),
                        )
                    });
                }
                self.studio.run(action, &self.dialogs);
            }
        }
        if ctx.input(|input| !input.pointer.primary_down() || input.pointer.any_released()) {
            self.studio.end_undo_gesture();
        }
    }
}

pub fn run() -> eframe::Result {
    let mut options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1370.0, 850.0])
            .with_min_inner_size([950.0, 600.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/waverust.png"))
    {
        options.viewport = options.viewport.with_icon(icon);
    }
    eframe::run_native(
        "WaveRust",
        options,
        Box::new(|cc| Ok(Box::new(WaveRustApp::new(&cc.egui_ctx)))),
    )
}

/// The same small binary provides the Windows per-user installer entry point.
pub fn setup_entry() -> bool {
    if waverust_audio::plugins::helper_entry() {
        return true;
    }
    let install = std::env::args_os().any(|arg| arg == "--install")
        || std::env::current_exe()
            .ok()
            .and_then(|path| {
                path.file_stem()
                    .map(|name| name.to_string_lossy().to_lowercase())
            })
            .is_some_and(|name| name.contains("waverust-setup"));
    if install && let Err(error) = waverust_app::maintenance::launch("install", false) {
        eprintln!("{error}");
    }
    install
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splash_draws_then_yields_to_the_editor() {
        let ctx = Context::default();
        let mut app = WaveRustApp::new(&ctx);
        app.studio.preferences.animations = true;
        app.splash_until = Some(Instant::now() + SPLASH_DURATION / 2);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 620.0),
            )),
            ..Default::default()
        };
        let frame = ctx.run(input(), |ctx| assert!(app.show_splash(ctx, false)));
        assert!(!frame.shapes.is_empty());

        app.splash_until = Some(Instant::now());
        let frame = ctx.run(input(), |ctx| assert!(!app.show_splash(ctx, false)));
        assert!(frame.shapes.is_empty());
        assert!(app.splash_until.is_none());

        app.splash_until = Some(Instant::now() + Duration::from_secs(30));
        let _ = ctx.run(input(), |ctx| assert!(!app.show_splash(ctx, true)));
        assert!(app.splash_until.is_none());
        assert!(app.editor_opened_at.is_none());

        app.studio.preferences.animations = false;
        app.splash_until = Some(Instant::now() + SPLASH_DURATION);
        let _ = ctx.run(input(), |ctx| assert!(app.show_splash(ctx, false)));
        assert!(app.editor_opened_at.is_none());
    }
}
