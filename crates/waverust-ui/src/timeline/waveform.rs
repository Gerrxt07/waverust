use crate::{
    theme::{Palette, color},
    timeline::grid::TimelineAxis,
};
use eframe::egui::{self, Align2, CornerRadius, FontId, Rect, Stroke, StrokeKind, pos2, vec2};
use waverust_core::{Clip, Library, Track, display_name};

const CLIP_HEADER_HEIGHT: f32 = 19.0;

pub struct ClipAppearance<'a> {
    pub track: &'a Track,
    pub clip: &'a Clip,
    pub start: usize,
    pub selected: bool,
    pub audible: bool,
    pub moving: bool,
}

pub fn paint_clip(
    painter: &egui::Painter,
    shown: Rect,
    axis: TimelineAxis,
    audio: &Library,
    palette: &Palette,
    appearance: ClipAppearance<'_>,
) {
    if !shown.is_positive() {
        return;
    }
    let ClipAppearance {
        track,
        clip,
        start,
        selected,
        audible,
        moving,
    } = appearance;

    let tint = if audible {
        color(track.color)
    } else {
        palette.border
    };
    let body_fill = if !audible {
        palette
            .canvas
            .lerp_to_gamma(palette.border, if selected { 0.36 } else { 0.24 })
    } else if moving {
        palette.panel.lerp_to_gamma(tint, 0.38)
    } else {
        palette
            .canvas
            .lerp_to_gamma(tint, if selected { 0.38 } else { 0.24 })
    };
    let header_fill = if !audible {
        palette
            .panel
            .lerp_to_gamma(palette.border, if selected { 0.45 } else { 0.32 })
    } else if moving {
        palette.panel.lerp_to_gamma(tint, 0.56)
    } else {
        palette
            .canvas
            .lerp_to_gamma(tint, if selected { 0.58 } else { 0.42 })
    };

    painter.rect_filled(shown, 4, body_fill);

    let header_height = CLIP_HEADER_HEIGHT.min(shown.height());
    let header_rect = Rect::from_min_size(shown.min, vec2(shown.width(), header_height));
    painter.rect_filled(
        header_rect,
        CornerRadius {
            nw: 4,
            ne: 4,
            sw: 0,
            se: 0,
        },
        header_fill,
    );
    painter.line_segment(
        [header_rect.left_bottom(), header_rect.right_bottom()],
        Stroke::new(
            1.0_f32,
            tint.gamma_multiply(if audible { 0.45 } else { 0.3 }),
        ),
    );

    let body_rect = Rect::from_min_max(
        pos2(
            shown.left(),
            (shown.top() + header_height).min(shown.bottom()),
        ),
        shown.max,
    );

    if let Some(file) = audio.get(&clip.path)
        && body_rect.height() > 4.0
    {
        let wave = if !audible {
            palette.inactive_track()
        } else if palette.dark && track.waveform == [30, 65, 110] {
            tint.lerp_to_gamma(palette.text, 0.72)
        } else {
            color(track.waveform)
        };
        let wave_painter = painter.with_clip_rect(body_rect);
        if axis.scale >= 1.0 {
            let samples = axis.visible_samples(body_rect, start, clip.length);
            for (channel, height_fraction) in [0.25, 0.75].into_iter().enumerate() {
                let y = body_rect.top() + height_fraction * body_rect.height();
                let amplitude = (body_rect.height() / 4.0 - 2.0).max(1.0);
                wave_painter.line_segment(
                    [pos2(body_rect.left(), y), pos2(body_rect.right(), y)],
                    Stroke::new(1.0_f32, wave.gamma_multiply(0.24)),
                );
                let points: Vec<_> = samples
                    .clone()
                    .map(|frame| {
                        let value = file.frames[clip.offset + frame - start][channel];
                        pos2(axis.x(frame as f64), y - value * amplitude)
                    })
                    .collect();
                if axis.scale >= 3.0 || points.len() == 1 {
                    for &point in &points {
                        wave_painter.circle_filled(point, 1.5, wave);
                    }
                }
                if points.len() > 1 {
                    wave_painter.add(egui::Shape::line(points, Stroke::new(1.0_f32, wave)));
                }
            }
        } else {
            let center = body_rect.center().y;
            let max_amp = (body_rect.height() * 0.45).max(1.0);
            wave_painter.line_segment(
                [
                    pos2(body_rect.left(), center),
                    pos2(body_rect.right(), center),
                ],
                Stroke::new(1.0_f32, wave.gamma_multiply(0.18)),
            );
            let mut pixel = body_rect.left().ceil();
            let end = start + clip.length;
            while pixel < body_rect.right() {
                let a = (axis.frame(pixel).floor() as usize).clamp(start, end - 1);
                let b = (axis.frame(pixel + 1.0).ceil() as usize).clamp(a + 1, end);
                let height = (file.peak(clip.offset + a - start, clip.offset + b - start)
                    * max_amp)
                    .max(0.5);
                wave_painter.line_segment(
                    [pos2(pixel, center - height), pos2(pixel, center + height)],
                    Stroke::new(1.0_f32, wave),
                );
                pixel += 1.0;
            }
        }
    }

    if shown.width() >= 34.0 {
        painter
            .with_clip_rect(header_rect.shrink2(vec2(5.0, 1.0)))
            .text(
                pos2(header_rect.left() + 6.0, header_rect.center().y),
                Align2::LEFT_CENTER,
                display_name(&clip.path),
                FontId::proportional(11.5),
                if audible { palette.text } else { palette.muted },
            );
    }

    let border_color = if selected {
        if audible {
            tint.lerp_to_gamma(palette.text, 0.42)
        } else {
            palette.text
        }
    } else if audible {
        tint.gamma_multiply(0.8)
    } else {
        palette.border
    };
    painter.rect_stroke(
        shown,
        4,
        Stroke::new(if selected { 1.75_f32 } else { 1.0 }, border_color),
        StrokeKind::Inside,
    );
}
