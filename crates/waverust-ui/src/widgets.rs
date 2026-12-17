use crate::theme::{Palette, RADIUS, RADIUS_SM, animate};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui, vec2,
};

/// Draw feedback inside the existing hitbox of a native or custom control.
pub fn control_feedback(ui: &Ui, response: &Response, accent: Color32) {
    if !response.enabled() || !ui.is_rect_visible(response.rect) {
        return;
    }
    let motion = ui.style().animation_time > 0.0;
    let hover = animate(
        ui.ctx(),
        response.id.with("hover"),
        response.hovered() || response.has_focus(),
        motion,
    );
    let press = animate(
        ui.ctx(),
        response.id.with("press"),
        response.is_pointer_button_down_on(),
        motion,
    );
    let strength = (0.32 * hover + 0.52 * press).min(1.0);
    if strength > 0.0 {
        ui.painter().rect_stroke(
            response.rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, accent.gamma_multiply(strength)),
            StrokeKind::Inside,
        );
    }
}

const FADER_WIDTH: f32 = 104.0;
const FADER_HEIGHT: f32 = 20.0;

/// Give horizontal mixer and effect controls the same rail and thumb dimensions.
pub fn fader(ui: &mut Ui, enabled: bool, slider: egui::Slider<'_>) -> Response {
    let accent = ui.visuals().selection.stroke.color;
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = FADER_WIDTH;
            ui.spacing_mut().slider_rail_height = 4.0;
            ui.spacing_mut().interact_size.y = FADER_HEIGHT;
            let visuals = ui.visuals_mut();
            let ink = visuals.text_color();
            visuals.selection.bg_fill = accent;
            visuals.widgets.inactive.bg_fill = visuals.extreme_bg_color;
            for state in [
                &mut visuals.widgets.inactive,
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
            ] {
                state.expansion = 0.0;
                state.corner_radius = CornerRadius::same(2);
                state.fg_stroke = Stroke::new(1.5_f32, ink);
            }
            visuals.widgets.hovered.bg_fill = accent;
            visuals.widgets.active.bg_fill = accent;
            ui.add_enabled(
                enabled,
                slider
                    .trailing_fill(true)
                    .handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 0.48 }),
            )
        })
        .inner;
    control_feedback(ui, &response, accent);
    response
}

/// Applies the inset field look to widgets added inside `ui`.
pub fn field_style(ui: &mut Ui, palette: &Palette) {
    let v = ui.visuals_mut();
    for (w, edge) in [
        (&mut v.widgets.inactive, palette.hairline),
        (&mut v.widgets.hovered, palette.border),
        (&mut v.widgets.active, palette.accent),
        (&mut v.widgets.open, palette.accent),
    ] {
        w.bg_fill = palette.recessed;
        w.weak_bg_fill = palette.recessed;
        w.bg_stroke = Stroke::new(1.0_f32, edge);
        w.corner_radius = CornerRadius::same(5);
    }
}

pub fn field<R>(ui: &mut Ui, palette: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        field_style(ui, palette);
        add(ui)
    })
    .inner
}

/// Transit-style 14 px checkbox: inset box with a hairline edge off, accent fill on.
pub fn checkbox(ui: &mut Ui, palette: &Palette, checked: &mut bool, label: &str) -> Response {
    let response = ui
        .scope(|ui| {
            let amount = animate(
                ui.ctx(),
                ui.id().with("checked"),
                *checked,
                ui.style().animation_time > 0.0,
            );
            ui.spacing_mut().icon_width = 14.0;
            ui.spacing_mut().icon_width_inner = 7.0;
            ui.spacing_mut().interact_size.y = 20.0;
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.visuals_mut().override_text_color = Some(palette.text);
            let v = ui.visuals_mut();
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
            ] {
                w.bg_fill = palette.recessed.lerp_to_gamma(palette.accent, amount);
                w.weak_bg_fill = w.bg_fill;
                w.bg_stroke = Stroke::new(1.0_f32, palette.border.gamma_multiply(1.0 - amount));
                w.fg_stroke = Stroke::new(2.0_f32, palette.elevated);
                w.corner_radius = CornerRadius::same(3);
            }
            ui.add(egui::Checkbox::new(
                checked,
                RichText::new(label).size(12.0).color(palette.text),
            ))
        })
        .inner;
    control_feedback(ui, &response, palette.accent);
    if response.changed() && ui.style().animation_time > 0.0 {
        ui.ctx().request_repaint();
    }
    response
}

/// Renders a two-option Transit-style recessed segmented switch. Returns `Some(true)` if `second`
/// was clicked while inactive, or `Some(false)` if `first` was clicked while `second` was active.
pub fn segmented_pair(
    ui: &mut Ui,
    palette: &Palette,
    first: &str,
    second: &str,
    second_active: bool,
) -> Option<bool> {
    let mut toggled = None;
    Frame::new()
        .fill(palette.recessed)
        .stroke(Stroke::new(1.0_f32, palette.hairline))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let active_fill = palette.elevated;
            let active_stroke = Stroke::new(1.0_f32, palette.border);
            let idle_stroke = Stroke::NONE;

            let first_btn = egui::Button::new(
                RichText::new(first)
                    .color(if !second_active {
                        palette.text
                    } else {
                        palette.muted
                    })
                    .size(12.0),
            )
            .fill(if !second_active {
                active_fill
            } else {
                Color32::TRANSPARENT
            })
            .stroke(if !second_active {
                active_stroke
            } else {
                idle_stroke
            })
            .corner_radius(CornerRadius::same(RADIUS as u8))
            .min_size(vec2(0.0, 20.0));

            let second_btn = egui::Button::new(
                RichText::new(second)
                    .color(if second_active {
                        palette.text
                    } else {
                        palette.muted
                    })
                    .size(12.0),
            )
            .fill(if second_active {
                active_fill
            } else {
                Color32::TRANSPARENT
            })
            .stroke(if second_active {
                active_stroke
            } else {
                idle_stroke
            })
            .corner_radius(CornerRadius::same(RADIUS as u8))
            .min_size(vec2(0.0, 20.0));

            let first = ui.add(first_btn);
            control_feedback(ui, &first, palette.accent);
            if first.clicked() && second_active {
                toggled = Some(false);
            }
            let second = ui.add(second_btn);
            control_feedback(ui, &second, palette.accent);
            if second.clicked() && !second_active {
                toggled = Some(true);
            }
        });
    toggled
}

/// Compact square DAW badge toggle (used for track Mute / Solo indicators).
pub fn mini_badge(
    ui: &mut Ui,
    palette: &Palette,
    letter: &str,
    active: bool,
    active_color: Color32,
    hint: &str,
) -> Response {
    let response = ui
        .scope(|ui| {
            let amount = animate(
                ui.ctx(),
                ui.id().with("active"),
                active,
                ui.style().animation_time > 0.0,
            );
            let fill = palette.button.lerp_to_gamma(active_color, amount);
            let stroke = Stroke::new(
                1.0_f32,
                palette.hairline.lerp_to_gamma(active_color, amount),
            );
            let text_color = palette.on_color(fill);
            ui.spacing_mut().button_padding = vec2(0.0, 0.0);
            ui.add(
                egui::Button::new(RichText::new(letter).color(text_color).strong().size(11.0))
                    .small()
                    .min_size(vec2(19.0, 16.0))
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(RADIUS_SM as u8)),
            )
        })
        .inner
        .on_hover_text(hint);
    control_feedback(ui, &response, active_color);
    response
}

/// Hairline vertical divider for transport/readout capsules.
pub fn capsule_divider(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, 16.0), Sense::hover());
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        Stroke::new(1.0_f32, palette.hairline),
    );
}

pub enum TransportIcon {
    Play,
    Pause,
    Stop,
}

/// A 34 x 28 transport button with a painted icon, matching Transit's transport metrics.
pub fn transport_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: TransportIcon,
    active: bool,
    hint: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(34.0, 28.0), Sense::click());
    let motion = ui.style().animation_time > 0.0;
    let hover = animate(
        ui.ctx(),
        response.id.with("transport_hover"),
        response.hovered(),
        motion,
    );
    let press = animate(
        ui.ctx(),
        response.id.with("transport_press"),
        response.is_pointer_button_down_on(),
        motion,
    );
    let playing = animate(
        ui.ctx(),
        response.id.with("transport_playing"),
        active,
        motion,
    );
    let fill = palette
        .button
        .lerp_to_gamma(palette.elevated, hover)
        .lerp_to_gamma(palette.panel.lerp_to_gamma(palette.accent, 0.38), playing)
        .lerp_to_gamma(palette.accent, 0.23 * press);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(RADIUS as u8), fill);
    let at = rect.center();
    let scale = if motion { 1.0 - 0.09 * press } else { 1.0 };
    let point = |x, y| at + vec2(x, y) * scale;
    match icon {
        TransportIcon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![point(-4.0, -6.0), point(6.0, 0.0), point(-4.0, 6.0)],
                palette.accent,
                Stroke::NONE,
            ));
        }
        TransportIcon::Pause => {
            for x in [-4.5, 1.5] {
                painter.rect_filled(
                    Rect::from_min_size(point(x, -6.0), vec2(2.5, 12.0) * scale),
                    1,
                    palette.text,
                );
            }
        }
        TransportIcon::Stop => {
            painter.rect_filled(
                Rect::from_center_size(at, vec2(9.5, 9.5) * scale),
                1,
                palette.text,
            );
        }
    }
    control_feedback(ui, &response, palette.accent);
    response.on_hover_text(hint)
}

/// A Transit readout well: a flat inset rectangle with centered monospace text.
pub fn readout(ui: &mut Ui, palette: &Palette, text: &str, width: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(RADIUS as u8), palette.recessed);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::monospace(13.0),
        color,
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fader_rail_size_does_not_depend_on_parent_spacing_or_value() {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.spacing_mut().slider_width = 180.0;
                ui.spacing_mut().interact_size.y = 36.0;
                let mut gain = 8.0;
                let gain = fader(
                    ui,
                    true,
                    egui::Slider::new(&mut gain, -20.0..=20.0).show_value(false),
                );
                ui.spacing_mut().slider_width = 50.0;
                ui.spacing_mut().interact_size.y = 16.0;
                let mut pan = -0.75;
                let pan = fader(
                    ui,
                    false,
                    egui::Slider::new(&mut pan, -1.0..=1.0).show_value(false),
                );
                assert_eq!(gain.rect.size(), vec2(FADER_WIDTH, FADER_HEIGHT));
                assert_eq!(pan.rect.size(), gain.rect.size());
            });
        });
    }
}
