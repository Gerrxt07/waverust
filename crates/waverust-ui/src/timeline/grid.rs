use crate::theme::Palette;
use eframe::egui::{self, Align2, FontId, Rect, Stroke, pos2};
use waverust_core::{MAX_FRAMES, SAMPLE_RATE, Session, beat_frames};

#[derive(Clone, Copy)]
pub struct TimelineAxis {
    pub left: f32,
    pub start: usize,
    pub scale: f64,
}

impl TimelineAxis {
    pub fn x(self, frame: f64) -> f32 {
        self.left + ((frame - self.start as f64) * self.scale) as f32
    }

    pub fn frame(self, x: f32) -> f64 {
        (self.start as f64 + (f64::from(x) - f64::from(self.left)) / self.scale)
            .clamp(0.0, MAX_FRAMES as f64)
    }

    pub fn visible_samples(
        self,
        bounds: Rect,
        start: usize,
        length: usize,
    ) -> std::ops::Range<usize> {
        let first = (self.frame(bounds.left()).floor() as usize)
            .saturating_sub(1)
            .max(start);
        let last = (self.frame(bounds.right()).ceil() as usize + 1).min(start + length);
        first..last
    }
}

pub fn time(frame: usize) -> String {
    let ms = frame as u64 * 1000 / u64::from(SAMPLE_RATE);
    format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

pub fn paint_timeline_grid(
    painter: &egui::Painter,
    axis: TimelineAxis,
    ruler: Rect,
    bottom: f32,
    session: &Session,
    palette: &Palette,
) {
    paint_grid(
        painter,
        axis,
        Some(ruler),
        ruler,
        ruler.bottom(),
        bottom,
        session,
        palette,
    );
}

/// Vertical grid lines across the lane area, for when the ruler is painted separately and fixed
/// at the top of the arrangement.
pub fn paint_lane_grid(
    painter: &egui::Painter,
    axis: TimelineAxis,
    bounds: Rect,
    top: f32,
    bottom: f32,
    session: &Session,
    palette: &Palette,
) {
    paint_grid(painter, axis, None, bounds, top, bottom, session, palette);
}

#[allow(clippy::too_many_arguments)]
fn paint_grid(
    painter: &egui::Painter,
    axis: TimelineAxis,
    ruler: Option<Rect>,
    x_bounds: Rect,
    grid_top: f32,
    grid_bottom: f32,
    session: &Session,
    palette: &Palette,
) {
    let labels = ruler.map(|ruler| painter.with_clip_rect(ruler));
    let first_frame = axis.frame(x_bounds.left());
    let last_frame = axis.frame(x_bounds.right());
    if axis.scale >= 1.0 {
        let tick = ((12.0 / axis.scale).ceil() as usize)
            .max(1)
            .next_power_of_two();
        let stride = tick * 8;
        let first = (first_frame.ceil() as usize).div_ceil(tick) * tick;
        for frame in (first..=last_frame.floor() as usize).step_by(tick) {
            let x = axis.x(frame as f64);
            let major = frame % stride == 0;
            painter.line_segment(
                [pos2(x, grid_top), pos2(x, grid_bottom)],
                Stroke::new(
                    1.0_f32,
                    if major {
                        palette.grid.gamma_multiply(0.75)
                    } else {
                        palette.grid.gamma_multiply(0.28)
                    },
                ),
            );
            if let (Some(labels), Some(ruler)) = (&labels, ruler) {
                painter.line_segment(
                    [
                        pos2(x, ruler.bottom() - if major { 10.0 } else { 5.0 }),
                        pos2(x, ruler.bottom()),
                    ],
                    Stroke::new(1.0_f32, palette.grid.gamma_multiply(0.7)),
                );
                if major {
                    labels.text(
                        pos2(x + 4.0, ruler.top() + 3.0),
                        Align2::LEFT_TOP,
                        format!("{frame} smp"),
                        FontId::monospace(10.0),
                        palette.text,
                    );
                    labels.text(
                        pos2(x + 4.0, ruler.bottom() - 3.0),
                        Align2::LEFT_BOTTOM,
                        time(frame),
                        FontId::monospace(9.5),
                        palette.muted,
                    );
                }
            }
        }
        return;
    }
    let period = beat_frames(session.bpm);
    let anchor = session.anchor as f64;
    let beat_pixels = period * axis.scale;
    let parts = [16_i64, 8, 4, 2, 1]
        .into_iter()
        .find(|parts| beat_pixels / (*parts as f64) >= 13.0)
        .unwrap_or(1);
    let step = if beat_pixels < 12.0 {
        ((12.0 / (beat_pixels * 4.0)).ceil() as i64).max(1) * 4
    } else {
        1
    };
    let stride = period * step as f64 / parts as f64;
    let first = ((first_frame - anchor) / stride).ceil() as i64;
    let last = ((last_frame - anchor) / stride).floor() as i64;
    for index in first..=last {
        let frame = anchor + index as f64 * stride;
        let x = axis.x(frame);
        let beat = index * step % parts == 0;
        let bar = index * step % (parts * 4) == 0;
        painter.line_segment(
            [pos2(x, grid_top), pos2(x, grid_bottom)],
            Stroke::new(
                1.0_f32,
                if bar {
                    palette.grid.gamma_multiply(0.85)
                } else {
                    palette.grid.gamma_multiply(if beat { 0.45 } else { 0.20 })
                },
            ),
        );
        if let (Some(labels), Some(ruler)) = (&labels, ruler) {
            painter.line_segment(
                [
                    pos2(
                        x,
                        if bar {
                            ruler.top() + 12.0
                        } else {
                            ruler.bottom() - if beat { 10.0 } else { 5.0 }
                        },
                    ),
                    pos2(x, ruler.bottom()),
                ],
                Stroke::new(
                    1.0_f32,
                    palette.grid.gamma_multiply(if bar { 0.9 } else { 0.45 }),
                ),
            );
            if bar {
                let bar_number = index * step / (parts * 4) + 1;
                labels.text(
                    pos2(x + 4.0, ruler.top() + 3.0),
                    Align2::LEFT_TOP,
                    if index < 0 {
                        "·".into()
                    } else {
                        bar_number.to_string()
                    },
                    FontId::proportional(11.0),
                    palette.text,
                );
                if beat_pixels * 4.0 >= 70.0 {
                    labels.text(
                        pos2(x + 4.0, ruler.bottom() - 3.0),
                        Align2::LEFT_BOTTOM,
                        time(frame.max(0.0).round() as usize),
                        FontId::monospace(9.5),
                        palette.muted,
                    );
                }
            }
        }
    }
}
