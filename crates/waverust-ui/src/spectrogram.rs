use crate::locale::text as tr;
use crate::timeline::grid::time;
use eframe::egui::{self, Color32, Context, TextureHandle};
use std::sync::Arc;
use waverust_core::{SAMPLE_RATE, model::SPECTRAL_WINDOW};

const BINS: usize = SPECTRAL_WINDOW / 2 + 1;
const FLOOR: f32 = -90.0;

#[derive(Default)]
pub struct SpectrogramView {
    texture: Option<(Arc<waverust_app::spectrogram::Spectrogram>, TextureHandle)>,
}

impl SpectrogramView {
    pub fn show(
        &mut self,
        ctx: &Context,
        source: &mut Option<Arc<waverust_app::spectrogram::Spectrogram>>,
        animations: bool,
    ) {
        let Some(data) = source else {
            self.texture = None;
            return;
        };
        if !self
            .texture
            .as_ref()
            .is_some_and(|(previous, _)| Arc::ptr_eq(previous, data))
        {
            let width = data.columns.len();
            let mut image = egui::ColorImage::filled([width, BINS], Color32::BLACK);
            for (x, column) in data.columns.iter().enumerate() {
                for (bin, db) in column.iter().enumerate() {
                    let level = ((*db - FLOOR) / -FLOOR).clamp(0.0, 1.0);
                    image.pixels[(BINS - 1 - bin) * width + x] = spectrum_color(level);
                }
            }
            self.texture = Some((
                Arc::clone(data),
                ctx.load_texture("source_spectrogram", image, egui::TextureOptions::NEAREST),
            ));
        }

        let Some((_, texture)) = &self.texture else {
            return;
        };
        let mut open = true;
        egui::Window::new(crate::locale::translate(
            crate::locale::language(ctx),
            "Source spectrogram",
        ))
        .id(egui::Id::new("spectrogram_window"))
        .fade_in(animations)
        .fade_out(animations)
        .open(&mut open)
        .default_width(680.0)
        .show(ctx, |ui| {
            ui.label(&data.name);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label("24 kHz");
                    ui.add_space(246.0);
                    ui.label("0 Hz");
                });
                let size = egui::vec2(ui.available_width().max(160.0), 280.0);
                let response =
                    ui.add(egui::Image::new((texture.id(), size)).sense(egui::Sense::hover()));
                if let Some(pointer) = response.hover_pos() {
                    let x = ((pointer.x - response.rect.left()) / response.rect.width())
                        .clamp(0.0, 1.0);
                    let y = ((response.rect.bottom() - pointer.y) / response.rect.height())
                        .clamp(0.0, 1.0);
                    let column =
                        ((x * data.columns.len() as f32) as usize).min(data.columns.len() - 1);
                    let bin = (y * (BINS - 1) as f32).round() as usize;
                    let frame = data.timeline_start + (x * data.frames as f32) as usize;
                    let hz = bin * SAMPLE_RATE as usize / SPECTRAL_WINDOW;
                    response.on_hover_text(format!(
                        "{} · {hz} Hz · {:.1} dBFS",
                        time(frame),
                        data.columns[column][bin]
                    ));
                }
            });
            ui.horizontal(|ui| {
                ui.label(time(data.timeline_start));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(time(data.timeline_start + data.frames));
                });
            });
            ui.label(tr(ui, "−90 to 0 dBFS · source audio"));
        });
        if !open {
            *source = None;
            self.texture = None;
        }
    }
}

fn spectrum_color(level: f32) -> Color32 {
    let dark = Color32::from_rgb(12, 17, 34);
    let mid = Color32::from_rgb(45, 98, 161);
    let bright = Color32::from_rgb(255, 219, 135);
    if level <= 0.5 {
        dark.lerp_to_gamma(mid, level * 2.0)
    } else {
        mid.lerp_to_gamma(bright, level * 2.0 - 1.0)
    }
}
