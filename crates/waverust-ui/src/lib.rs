pub mod dialogs;
mod effects;
pub mod file_drop;
pub mod settings;
pub mod shortcuts;
mod spectrogram;
pub mod theme;
pub mod timeline;
pub mod toolbar;
pub mod widgets;

use dialogs::RfdDialogs;
use eframe::egui::{self, Context, Frame, Margin};
use file_drop::FileDrop;
use std::sync::Arc;
use theme::Palette;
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
    dialogs: RfdDialogs,
    spectrogram: spectrogram::SpectrogramView,
}

impl WaveRustApp {
    pub fn new(ctx: &Context) -> Self {
        let notifier = Arc::new(EguiNotifier(ctx.clone()));
        let studio = Studio::new(notifier);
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
            dialogs: RfdDialogs,
            spectrogram: Default::default(),
        }
    }
}

impl eframe::App for WaveRustApp {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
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
        let mut command = None;
        if let Some(key) = shortcuts::pressed(ctx) {
            if let Some(action) = self.studio.binding {
                self.studio.apply_binding(action, key);
            } else if !ctx.wants_keyboard_input() {
                command = self
                    .studio
                    .preferences
                    .shortcuts
                    .iter()
                    .find_map(|(&action, binding)| (*binding == key).then_some(action));
            }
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
        palette.apply(ctx);

        toolbar::command_bars(
            &mut self.studio,
            self.logo.as_ref(),
            ctx,
            &palette,
            &mut command,
        );
        if let Some((_, wav)) = &self.studio.export_warning {
            let peak = 20.0 * wav.peak.log10();
            let mut decision = None;
            egui::Window::new("WAV export clipping")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!(
                        "Peak {peak:+.1} dBFS. The WAV clips samples above 0 dBFS."
                    ));
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            decision = Some(false);
                        }
                        if ui.button("Export anyway").clicked() {
                            decision = Some(true);
                        }
                    });
                });
            if let Some(confirm) = decision {
                self.studio.finish_wav_export(confirm);
            }
        }
        if let Some(delay) = self.studio.autosave_delay() {
            ctx.request_repaint_after(delay);
        }
        toolbar::status_bar(&self.studio, ctx, &palette);

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.canvas)
                    .inner_margin(Margin::same(0)),
            )
            .show(ctx, |ui| {
                timeline::arrangement(&mut self.studio, ui, &mut command, dropped);
            });

        self.spectrogram.show(ctx, &mut self.studio.spectrogram);
        if self.studio.settings {
            settings::settings_panel(&mut self.studio, ctx);
        }
        if let Some(action) = command {
            self.studio.run(action, &self.dialogs);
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
