use crate::{
    theme::{Palette, color},
    timeline::grid::TimelineAxis,
};
use eframe::egui::{self, Align2, CornerRadius, FontId, Rect, Stroke, StrokeKind, pos2, vec2};
use waverust_core::{Clip, Library, Track, display_name};

use std::sync::{Arc, Weak};

#[derive(PartialEq)]
struct MeshKey {
    id: waverust_core::ClipId,
    body: Rect,
    visible: Rect,
    axis_start: usize,
    axis_left: f32,
    scale: f64,
    clip_start: usize,
    clip_offset: usize,
    clip_length: usize,
    reversed: bool,
    silent: bool,
    moving: bool,
    color: egui::Color32,
}

#[derive(Clone)]
struct MeshEntry {
    key: Arc<MeshKey>,
    file: Weak<waverust_core::Audio>,
    mesh: Arc<egui::Mesh>,
}

pub const CLIP_HEADER_HEIGHT: f32 = 14.0;

pub struct ClipAppearance<'a> {
    pub track: &'a Track,
    pub clip: &'a Clip,
    pub start: usize,
    pub selected: bool,
    /// Animated selection amount 0..1.
    pub selection: f32,
    pub audible: bool,
    pub moving: bool,
    /// Fades to draw (includes automatic crossfade spans when enabled).
    pub fade_in: usize,
    pub fade_out: usize,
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
        selection,
        audible,
        moving,
        fade_in,
        fade_out,
    } = appearance;

    let tint = if audible {
        color(track.color)
    } else {
        palette.border
    };
    let sel = selection.clamp(0.0, 1.0);
    let body_fill = if !audible {
        palette
            .canvas
            .lerp_to_gamma(palette.border, if selected { 0.36 } else { 0.24 })
    } else if moving {
        palette.panel.lerp_to_gamma(tint, 0.38)
    } else {
        palette.canvas.lerp_to_gamma(tint, 0.20 + 0.16 * sel)
    };
    let header_fill = if !audible {
        palette
            .panel
            .lerp_to_gamma(palette.border, if selected { 0.45 } else { 0.32 })
    } else if moving {
        palette.panel.lerp_to_gamma(tint, 0.56)
    } else {
        palette.canvas.lerp_to_gamma(tint, 0.38 + 0.20 * sel)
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
            let from = samples.start.saturating_sub(start);
            let to = samples.end.saturating_sub(start);
            let (from, to) = if clip.effects.reversed {
                (
                    clip.length.saturating_sub(to),
                    clip.length.saturating_sub(from),
                )
            } else {
                (from, to)
            };
            let mut values = if clip.effects.silent {
                vec![[0.0; 2]; samples.len()]
            } else {
                file.read_range(clip.offset + from..clip.offset + to)
                    .unwrap_or_else(|_| vec![[0.0; 2]; samples.len()])
            };
            if clip.effects.reversed {
                values.reverse();
            }
            for (channel, height_fraction) in [0.25, 0.75].into_iter().enumerate() {
                let y = body_rect.top() + height_fraction * body_rect.height();
                let amplitude = (body_rect.height() / 4.0 - 2.0).max(1.0);
                wave_painter.line_segment(
                    [pos2(body_rect.left(), y), pos2(body_rect.right(), y)],
                    Stroke::new(1.0_f32, wave.gamma_multiply(0.24)),
                );
                let points: Vec<_> = samples
                    .clone()
                    .zip(&values)
                    .map(|(frame, sample)| {
                        pos2(axis.x(frame as f64), y - sample[channel] * amplitude)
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
            let visible = body_rect.intersect(wave_painter.clip_rect());
            let key = MeshKey {
                id: clip.id,
                body: body_rect,
                visible,
                axis_start: axis.start,
                axis_left: axis.left,
                scale: axis.scale,
                clip_start: start,
                clip_offset: clip.offset,
                clip_length: clip.length,
                reversed: clip.effects.reversed,
                silent: clip.effects.silent,
                moving,
                color: wave,
            };
            let file_ref = Arc::downgrade(file);
            let cache_id = egui::Id::new("waveform_meshes");
            let cached = painter.ctx().data(|data| {
                data.get_temp::<Vec<MeshEntry>>(cache_id)
                    .and_then(|entries| {
                        entries
                            .iter()
                            .find(|entry| *entry.key == key && entry.file.ptr_eq(&file_ref))
                            .map(|entry| Arc::clone(&entry.mesh))
                    })
            });
            let mesh = cached.unwrap_or_else(|| {
                let mut mesh = egui::Mesh::default();
                let end = start + clip.length;
                let amplitude = body_rect.height() * 0.22;
                let centers = [
                    body_rect.top() + body_rect.height() * 0.25,
                    body_rect.top() + body_rect.height() * 0.75,
                ];
                for x in visible.left().floor() as i32..visible.right().ceil() as i32 {
                    let x = x as f32;
                    let a = (axis.frame(x).floor() as usize).clamp(start, end - 1);
                    let b = (axis.frame(x + 1.0).ceil() as usize).clamp(a + 1, end);
                    let (a, b) = if clip.effects.reversed {
                        (end - b, end - a)
                    } else {
                        (a - start, b - start)
                    };
                    let peaks = file.extrema(clip.offset + a, clip.offset + b);
                    for (channel, center) in centers.into_iter().enumerate() {
                        let top = if clip.effects.silent {
                            center
                        } else {
                            center - peaks.max[channel] * amplitude
                        };
                        let bottom = if clip.effects.silent {
                            center
                        } else {
                            center - peaks.min[channel] * amplitude
                        };
                        mesh.add_colored_rect(
                            Rect::from_min_max(pos2(x, top), pos2(x + 1.0, bottom.max(top + 0.5))),
                            wave,
                        );
                    }
                }
                let mesh = Arc::new(mesh);
                painter.ctx().data_mut(|data| {
                    let entries = data.get_temp_mut_or_default::<Vec<MeshEntry>>(cache_id);
                    entries.retain(|entry| {
                        (entry.key.id != clip.id || entry.key.moving != moving)
                            && entry.file.strong_count() > 0
                    });
                    if entries.len() >= 48 {
                        entries.remove(0);
                    }
                    entries.push(MeshEntry {
                        key: Arc::new(key),
                        file: file_ref,
                        mesh: Arc::clone(&mesh),
                    });
                });
                mesh
            });
            wave_painter.add(egui::Shape::Mesh(mesh));
        }
    }

    // Fade overlays and curve lines, drawn over the waveform with the handles at the top corners.
    paint_fades(
        painter,
        body_rect,
        axis,
        start,
        clip.length,
        fade_in,
        fade_out,
        tint,
        palette,
        selected,
    );

    if shown.width() >= 34.0 {
        painter
            .with_clip_rect(header_rect.shrink2(vec2(5.0, 0.0)))
            .text(
                pos2(header_rect.left() + 5.0, header_rect.center().y),
                Align2::LEFT_CENTER,
                display_name(&clip.path),
                FontId::proportional(10.5),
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
            .lerp_to_gamma(palette.text, 0.18 * sel)
    } else {
        palette.border
    };
    painter.rect_stroke(
        shown,
        4,
        Stroke::new(1.0_f32 + 0.75 * sel, border_color),
        StrokeKind::Inside,
    );
}

pub fn fade_handles(
    body_top: f32,
    axis: TimelineAxis,
    start: usize,
    length: usize,
    fade_in: usize,
    fade_out: usize,
) -> [egui::Pos2; 2] {
    let end = start + length;
    let left = axis.x(start as f64);
    let right = axis.x(end as f64);
    let inset = 3.0_f32.min((right - left) / 3.0);
    let x_in = if fade_in == 0 {
        left + inset
    } else {
        axis.x((start + fade_in) as f64)
    };
    let x_out = if fade_out == 0 {
        right - inset
    } else {
        axis.x((end - fade_out) as f64)
    };
    let out_y = if (x_in - x_out).abs() <= 7.0 {
        body_top + 11.0
    } else {
        body_top + 2.0
    };
    [pos2(x_in, body_top + 2.0), pos2(x_out, out_y)]
}

#[allow(clippy::too_many_arguments)]
fn paint_fades(
    painter: &egui::Painter,
    body: Rect,
    axis: TimelineAxis,
    start: usize,
    length: usize,
    fade_in: usize,
    fade_out: usize,
    tint: egui::Color32,
    palette: &Palette,
    selected: bool,
) {
    if body.height() < 8.0 || body.width() < 6.0 {
        return;
    }
    let paint = painter.with_clip_rect(body);
    let clip_left = axis.x(start as f64);
    let clip_right = axis.x((start + length) as f64);
    let shade = egui::Color32::from_black_alpha(if palette.dark { 58 } else { 34 });
    let line_color = if selected {
        palette.text
    } else {
        tint.lerp_to_gamma(palette.text, 0.35)
    };
    let top = body.top() + 2.0;
    let bottom = body.bottom() - 1.0;

    if fade_in > 0 {
        let end = axis
            .x((start + fade_in.min(length)) as f64)
            .clamp(body.left(), body.right());
        let left = clip_left.clamp(body.left(), body.right());
        if end > left {
            paint.add(egui::Shape::convex_polygon(
                vec![pos2(left, top), pos2(end, top), pos2(left, bottom)],
                shade,
                Stroke::NONE,
            ));
            paint.line_segment(
                [pos2(left, bottom), pos2(end, top)],
                Stroke::new(1.5_f32, line_color),
            );
        }
    }

    if fade_out > 0 {
        let fade_start = axis
            .x((start + length.saturating_sub(fade_out.min(length))) as f64)
            .clamp(body.left(), body.right());
        let right = clip_right.clamp(body.left(), body.right());
        if right > fade_start {
            paint.add(egui::Shape::convex_polygon(
                vec![pos2(fade_start, top), pos2(right, top), pos2(right, bottom)],
                shade,
                Stroke::NONE,
            ));
            paint.line_segment(
                [pos2(fade_start, top), pos2(right, bottom)],
                Stroke::new(1.5_f32, line_color),
            );
        }
    }
    let handles = fade_handles(body.top(), axis, start, length, fade_in, fade_out);
    for (point, length) in handles.into_iter().zip([fade_in, fade_out]) {
        if body.contains(point) {
            paint.rect_filled(
                Rect::from_center_size(point, vec2(5.0, 5.0)),
                1,
                if length > 0 {
                    line_color
                } else {
                    line_color.gamma_multiply(0.55)
                },
            );
        }
    }
}
