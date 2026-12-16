pub mod beat_maker;
pub mod dialogs;
pub mod file_drop;
pub mod library_panel;
pub mod settings;
pub mod shortcuts;
pub mod theme;
pub mod timeline;
pub mod toolbar;
pub mod widgets;

use dialogs::RfdDialogs;
use eframe::egui::{self, Context, Frame, Margin, Stroke};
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
        }
    }
}

impl eframe::App for WaveRustApp {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.studio.poll();
        if self.studio.playing || self.studio.beat_playing || self.studio.pending.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.studio.allow_discard(&self.dialogs)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let dropped = if self.studio.beat_mode {
            None
        } else {
            FileDrop::read(ctx)
        };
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
        ctx.set_visuals(palette.visuals());

        toolbar::command_bars(
            &mut self.studio,
            self.logo.as_ref(),
            ctx,
            &palette,
            &mut command,
        );
        toolbar::status_bar(&self.studio, ctx, &palette);

        egui::SidePanel::right("library")
            .exact_width(232.0)
            .frame(
                Frame::new()
                    .fill(palette.panel)
                    .stroke(Stroke::new(1.0_f32, palette.hairline))
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                library_panel::library_panel(&mut self.studio, ui, &mut command);
            });

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.canvas)
                    .inner_margin(Margin::same(10)),
            )
            .show(ctx, |ui| {
                if self.studio.beat_mode {
                    beat_maker::beat_maker(&mut self.studio, ui, &mut command);
                } else {
                    timeline::arrangement(&mut self.studio, ui, &mut command, dropped);
                }
            });

        if self.studio.settings {
            settings::settings_panel(&mut self.studio, ctx);
        }
        if let Some(action) = command {
            self.studio.run(action, &self.dialogs);
        }
    }
}

pub fn run() -> eframe::Result {
    let mut options = eframe::NativeOptions {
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
