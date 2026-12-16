use crate::theme::{CONTROL_H, Palette, RADIUS, RADIUS_SM};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui, vec2,
};

pub fn button(ui: &mut Ui, palette: &Palette, label: &str) -> Response {
    let fill = if ui.ctx().is_pointer_over_area() {
        palette.button
    } else {
        palette.elevated
    };
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = vec2(12.0, 4.0);
        ui.add(
            egui::Button::new(RichText::new(label).size(12.0).color(palette.text))
                .fill(fill)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(5))
                .min_size(vec2(0.0, CONTROL_H)),
        )
    })
    .inner
}

pub fn default_button(ui: &mut Ui, palette: &Palette, label: &str) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = vec2(16.0, 4.0);
        ui.add(
            egui::Button::new(
                RichText::new(label)
                    .size(12.0)
                    .strong()
                    .color(palette.on_accent()),
            )
            .fill(palette.accent)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(5))
            .min_size(vec2(0.0, CONTROL_H)),
        )
    })
    .inner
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
    let on = *checked;
    ui.scope(|ui| {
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
            w.bg_fill = if on { palette.accent } else { palette.recessed };
            w.weak_bg_fill = w.bg_fill;
            w.bg_stroke = if on {
                Stroke::NONE
            } else {
                Stroke::new(1.0_f32, palette.border)
            };
            w.fg_stroke = Stroke::new(2.0_f32, palette.elevated);
            w.corner_radius = CornerRadius::same(3);
        }
        ui.add(egui::Checkbox::new(
            checked,
            RichText::new(label).size(12.0).color(palette.text),
        ))
    })
    .inner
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

            if ui.add(first_btn).clicked() && second_active {
                toggled = Some(false);
            }
            if ui.add(second_btn).clicked() && !second_active {
                toggled = Some(true);
            }
        });
    toggled
}

/// Compact pill toggle with accent outline and subtle accent fill when active.
pub fn pill_toggle(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    active: bool,
    hint: &str,
) -> Response {
    let fill = if active {
        palette.panel.lerp_to_gamma(palette.accent, 0.24)
    } else {
        palette.button
    };
    let stroke = if active {
        Stroke::new(1.0_f32, palette.accent)
    } else {
        Stroke::new(1.0_f32, palette.hairline)
    };
    let text_color = if active { palette.text } else { palette.muted };
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = vec2(10.0, 4.0);
        ui.add(
            egui::Button::new(RichText::new(label).color(text_color).size(12.0))
                .fill(fill)
                .stroke(stroke)
                .corner_radius(CornerRadius::same(4))
                .min_size(vec2(0.0, CONTROL_H)),
        )
    })
    .inner
    .on_hover_text(hint)
}

/// Primary accent action pill button.
pub fn accent_button(ui: &mut Ui, palette: &Palette, label: &str) -> Response {
    default_button(ui, palette, label)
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
    let (fill, stroke, text_color) = if active {
        (
            active_color,
            Stroke::new(1.0_f32, active_color),
            palette.on_color(active_color),
        )
    } else {
        (
            palette.button,
            Stroke::new(1.0_f32, palette.hairline),
            palette.text,
        )
    };
    ui.add_sized(
        [19.0, 16.0],
        egui::Button::new(RichText::new(letter).color(text_color).strong().size(11.0))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(RADIUS_SM as u8)),
    )
    .on_hover_text(hint)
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
    let fill = if active {
        palette.accent.gamma_multiply(0.35)
    } else if response.hovered() {
        palette.elevated
    } else {
        palette.button
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(RADIUS as u8), fill);
    let at = rect.center();
    match icon {
        TransportIcon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at + vec2(-4.0, -6.0),
                    at + vec2(6.0, 0.0),
                    at + vec2(-4.0, 6.0),
                ],
                palette.accent,
                Stroke::NONE,
            ));
        }
        TransportIcon::Pause => {
            for x in [-4.5, 1.5] {
                painter.rect_filled(
                    Rect::from_min_size(at + vec2(x, -6.0), vec2(2.5, 12.0)),
                    1,
                    palette.text,
                );
            }
        }
        TransportIcon::Stop => {
            painter.rect_filled(Rect::from_center_size(at, vec2(9.5, 9.5)), 1, palette.text);
        }
    }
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

/// A subtle hoverable row in the browser panel.
pub fn browser_row(
    ui: &mut Ui,
    palette: &Palette,
    rect: Rect,
    label: &str,
    selected: bool,
) -> Response {
    let response = ui.interact(rect, ui.id().with(("browser_row", label)), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 0.0, palette.accent.gamma_multiply(0.26));
    } else if response.hovered() {
        painter.rect_filled(rect, 0.0, palette.button);
    }
    painter.with_clip_rect(rect).text(
        rect.left_center() + vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        palette.text,
    );
    response
}

pub fn field_rect(
    ui: &mut Ui,
    palette: &Palette,
    rect: Rect,
    hint: &str,
    text: &mut String,
) -> Response {
    ui.painter()
        .rect_filled(rect, CornerRadius::same(5), palette.recessed);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, palette.hairline),
        StrokeKind::Inside,
    );
    let margin = Margin {
        left: 24,
        right: 4,
        top: 3,
        bottom: 3,
    };
    field(ui, palette, |ui| {
        ui.put(
            rect,
            egui::TextEdit::singleline(text)
                .hint_text(hint)
                .margin(margin)
                .desired_width(rect.width()),
        )
    })
}
