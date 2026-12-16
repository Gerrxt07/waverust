use crate::theme::Palette;
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Ui};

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
            .corner_radius(CornerRadius::same(4));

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
            .corner_radius(CornerRadius::same(4));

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
) -> egui::Response {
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
    ui.add(
        egui::Button::new(RichText::new(label).color(text_color).size(12.0))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(4)),
    )
    .on_hover_text(hint)
}

/// Primary accent action pill button.
pub fn accent_button(ui: &mut Ui, palette: &Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .color(palette.on_accent())
                .strong()
                .size(12.0),
        )
        .fill(palette.accent)
        .stroke(Stroke::new(1.0_f32, palette.accent))
        .corner_radius(CornerRadius::same(4)),
    )
}

/// Compact square DAW badge toggle (used for track Mute / Solo indicators).
pub fn mini_badge(
    ui: &mut Ui,
    palette: &Palette,
    letter: &str,
    active: bool,
    active_color: Color32,
    hint: &str,
) -> egui::Response {
    let (fill, stroke, text_color) = if active {
        (
            active_color,
            Stroke::new(1.0_f32, active_color),
            palette.on_color(active_color),
        )
    } else {
        (
            palette.recessed,
            Stroke::new(1.0_f32, palette.hairline),
            palette.muted,
        )
    };
    ui.add_sized(
        [20.0, 19.0],
        egui::Button::new(RichText::new(letter).color(text_color).strong().size(11.0))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(3)),
    )
    .on_hover_text(hint)
}

/// Hairline vertical divider for transport/readout capsules.
pub fn capsule_divider(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(1.0, 16.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        Stroke::new(1.0_f32, palette.hairline),
    );
}
