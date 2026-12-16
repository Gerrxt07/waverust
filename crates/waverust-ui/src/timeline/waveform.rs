use crate::{
    theme::{Palette, color},
    timeline::grid::TimelineAxis,
};
use eframe::egui::{self, Align2, FontId, Rect, Stroke, StrokeKind, pos2, vec2};
use waverust_core::{Clip, Library, Track, display_name};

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
    let fill = if !audible {
        palette
            .canvas
            .lerp_to_gamma(palette.border, if selected { 0.42 } else { 0.30 })
    } else if moving {
        palette.panel.lerp_to_gamma(tint, 0.35)
    } else {
        tint.gamma_multiply(if selected { 0.48 } else { 0.31 })
    };
    painter.rect_filled(shown, 5, fill);
    if let Some(file) = audio.get(&clip.path) {
        let wave = if !audible {
            palette.inactive_track()
        } else if palette.dark && track.waveform == [30, 65, 110] {
            tint.lerp_to_gamma(palette.text, 0.62)
        } else {
            color(track.waveform)
        };
        let wave_painter = painter.with_clip_rect(shown);
        if axis.scale >= 1.0 {
            let samples = axis.visible_samples(shown, start, clip.length);
            for (channel, height_fraction) in [0.25, 0.75].into_iter().enumerate() {
                let y = shown.top() + 18.0 + height_fraction * (shown.height() - 18.0);
                let amplitude = (shown.height() - 18.0) / 4.0 - 2.0;
                wave_painter.line_segment(
                    [pos2(shown.left(), y), pos2(shown.right(), y)],
                    Stroke::new(1.0_f32, wave.gamma_multiply(0.27)),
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
                        wave_painter.circle_filled(point, 1.6, wave);
                    }
                }
                if points.len() > 1 {
                    wave_painter.add(egui::Shape::line(points, Stroke::new(1.0_f32, wave)));
                }
            }
        } else {
            let center = shown.center().y + 6.0;
            let mut pixel = shown.left().ceil();
            let end = start + clip.length;
            while pixel < shown.right() {
                let a = (axis.frame(pixel).floor() as usize).clamp(start, end - 1);
                let b = (axis.frame(pixel + 1.0).ceil() as usize).clamp(a + 1, end);
                let height =
                    (file.peak(clip.offset + a - start, clip.offset + b - start) * 28.0).max(0.5);
                wave_painter.line_segment(
                    [pos2(pixel, center - height), pos2(pixel, center + height)],
                    Stroke::new(1.0_f32, wave),
                );
                pixel += 1.0;
            }
        }
    }
    if shown.width() >= 34.0 {
        painter.with_clip_rect(shown.shrink(2.0)).text(
            shown.left_top() + vec2(7.0, 5.0),
            Align2::LEFT_TOP,
            display_name(&clip.path),
            FontId::proportional(12.0),
            if audible { palette.text } else { palette.muted },
        );
    }
    painter.rect_stroke(
        shown,
        5,
        Stroke::new(if selected { 2.0_f32 } else { 1.0 }, tint),
        StrokeKind::Inside,
    );
}
