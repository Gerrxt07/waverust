use eframe::egui::{
    self, Color32, Context, CornerRadius, FontId, Margin, Stroke, TextStyle, Visuals, vec2,
};
use waverust_core::{Preferences, Theme};

/// Layout metrics shared with Transit's studio chrome (points).
pub const SPACE: f32 = 8.0;
pub const RADIUS: f32 = 4.0;
pub const RADIUS_SM: f32 = 2.0;
pub const MENU_BAR_H: f32 = 32.0;
pub const MENU_ITEM_H: f32 = 22.0;
pub const TRANSPORT_H: f32 = 40.0;
pub const STATUS_H: f32 = 22.0;
pub const RULER_H: f32 = 34.0;
pub const CLIP_NAME_H: f32 = 14.0;
pub const TRACK_HEADER_W: f32 = 236.0;
pub const TRACK_ROW_H: f32 = 128.0;
pub const CONTROL_H: f32 = 26.0;
pub const NEW_TRACK_H: f32 = 52.0;

pub fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub const MOTION_SECONDS: f32 = 0.14;

/// A 0..1 animation amount, or the static value when interface animation is disabled.
pub fn animate(ctx: &Context, id: egui::Id, value: bool, enabled: bool) -> f32 {
    if enabled {
        ctx.animate_bool_with_time_and_easing(
            id,
            value,
            MOTION_SECONDS,
            egui::emath::easing::quadratic_out,
        )
    } else if value {
        1.0
    } else {
        0.0
    }
}

pub struct Palette {
    pub dark: bool,
    pub canvas: Color32,
    pub recessed: Color32,
    pub panel: Color32,
    pub chrome: Color32,
    pub elevated: Color32,
    pub button: Color32,
    pub border: Color32,
    pub hairline: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub grid: Color32,
    pub playhead: Color32,
    pub mute: Color32,
    pub solo: Color32,
}

impl Palette {
    pub fn new(preferences: &Preferences) -> Self {
        let colors = preferences.colors();
        let dark = preferences.theme.is_dark();
        let (recessed, panel, chrome, elevated, button, border, hairline, text, muted) = if dark {
            (
                [38, 41, 47],
                [53, 57, 65],
                [46, 49, 57],
                [63, 68, 78],
                [67, 72, 82],
                [84, 92, 106],
                [70, 76, 88],
                [238, 241, 246],
                [168, 177, 191],
            )
        } else {
            (
                [226, 231, 238],
                [236, 240, 246],
                [245, 247, 250],
                [255, 255, 255],
                [229, 234, 241],
                [198, 207, 219],
                [214, 221, 231],
                [26, 37, 52],
                [88, 103, 124],
            )
        };
        let tint = match preferences.theme {
            Theme::Light | Theme::Dark => None,
            preset => Some(color(preset.colors().background)),
        };
        let surface =
            |base| tint.map_or_else(|| color(base), |tint| color(base).lerp_to_gamma(tint, 0.62));
        let ink =
            |base| tint.map_or_else(|| color(base), |tint| color(base).lerp_to_gamma(tint, 0.12));
        Self {
            dark,
            canvas: color(colors.background),
            recessed: surface(recessed),
            panel: surface(panel),
            chrome: surface(chrome),
            elevated: surface(elevated),
            button: surface(button),
            border: surface(border),
            hairline: surface(hairline),
            text: ink(text),
            muted: ink(muted),
            accent: color(colors.accent),
            grid: color(colors.grid),
            playhead: color(colors.playhead),
            mute: Color32::from_rgb(186, 56, 62),
            solo: Color32::from_rgb(206, 146, 48),
        }
    }

    pub fn visuals(&self) -> Visuals {
        let mut visuals = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.override_text_color = Some(self.text);
        visuals.panel_fill = self.panel;
        visuals.window_fill = self.panel;
        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        visuals.window_corner_radius = CornerRadius::same(8);
        visuals.extreme_bg_color = self.recessed;
        visuals.faint_bg_color = self.recessed;
        visuals.popup_shadow = eframe::egui::Shadow {
            offset: [0, 4],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(if self.dark { 96 } else { 28 }),
        };
        let selected = self.panel.lerp_to_gamma(self.accent, 0.24);
        visuals.selection.bg_fill = selected;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);
        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = self.panel;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.hairline);
        widgets.noninteractive.fg_stroke.color = self.muted;
        widgets.inactive.bg_fill = self.elevated;
        widgets.inactive.weak_bg_fill = self.button;
        widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.hairline);
        widgets.inactive.fg_stroke.color = self.text;
        widgets.hovered.bg_fill = selected;
        widgets.hovered.weak_bg_fill = self.elevated;
        widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.hairline);
        widgets.hovered.fg_stroke.color = self.text;
        widgets.active.bg_fill = self.panel.lerp_to_gamma(self.accent, 0.34);
        widgets.active.weak_bg_fill = self.panel.lerp_to_gamma(self.accent, 0.30);
        widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        widgets.active.fg_stroke.color = self.text;
        widgets.open.weak_bg_fill = self.elevated;
        for style in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            style.corner_radius = CornerRadius::same(5);
        }
        visuals
    }

    /// Applies the palette and Transit's application-chrome metrics to the context.
    pub fn apply(&self, ctx: &Context, animations: bool) {
        if (ctx.style().animation_time > 0.0) != animations {
            ctx.clear_animations();
        }
        ctx.set_visuals(self.visuals());
        ctx.style_mut(|st| {
            st.animation_time = if animations { MOTION_SECONDS } else { 0.0 };
            st.spacing.item_spacing = vec2(SPACE, SPACE / 2.0);
            st.spacing.button_padding = vec2(12.0, 4.0);
            st.spacing.interact_size.y = CONTROL_H;
            st.spacing.menu_margin = Margin::same(4);
            st.spacing.window_margin = Margin::same(SPACE as i8);
            st.text_styles
                .insert(TextStyle::Body, FontId::proportional(12.0));
            st.text_styles
                .insert(TextStyle::Button, FontId::proportional(12.0));
            st.text_styles
                .insert(TextStyle::Heading, FontId::proportional(14.0));
        });
    }

    pub fn card_frame(&self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.panel)
            .stroke(Stroke::new(1.0_f32, self.hairline))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(14, 12))
    }

    pub fn readout_frame(&self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.recessed)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(RADIUS as u8))
            .inner_margin(Margin::symmetric(8, 3))
    }

    pub fn inactive_track(&self) -> Color32 {
        Color32::from_gray(if self.dark { 126 } else { 148 })
    }

    pub fn on_accent(&self) -> Color32 {
        contrast_ink(self.accent)
    }

    pub fn on_color(&self, bg: Color32) -> Color32 {
        contrast_ink(bg)
    }

    /// The lane fill for row `index` (Transit's alternating lane grounds).
    pub fn lane(&self, index: usize) -> Color32 {
        if index % 2 == 1 {
            self.canvas.lerp_to_gamma(self.chrome, 0.32)
        } else {
            self.canvas
        }
    }

    /// The track header fill for row `index`, selected or not.
    pub fn header(&self, index: usize, selected: bool, tint: Color32) -> Color32 {
        if selected {
            self.chrome.lerp_to_gamma(tint, 0.18)
        } else if index % 2 == 1 {
            self.chrome.lerp_to_gamma(self.canvas, 0.20)
        } else {
            self.chrome
        }
    }
}

fn contrast_ink(bg: Color32) -> Color32 {
    let [r, g, b, _] = bg.to_array();
    let brightness = (u32::from(r) * 2126 + u32::from(g) * 7152 + u32::from(b) * 722) / 10_000;
    if brightness >= 145 {
        Color32::from_rgb(24, 31, 43)
    } else {
        Color32::WHITE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_motion_settles_native_and_custom_transitions_immediately() {
        let ctx = Context::default();
        let palette = Palette::new(&Preferences::default());
        let id = egui::Id::new("test_motion");
        let run = |time, motion, active| {
            let _ = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| {
                    palette.apply(ctx, motion);
                    let custom = animate(ctx, id, active, motion);
                    let native = ctx.animate_bool(id.with("native"), active);
                    if motion && active {
                        assert!(custom > 0.0 && custom < 1.0);
                        assert!(native > 0.0 && native < 1.0);
                    } else {
                        assert_eq!(custom, f32::from(active));
                        assert_eq!(native, f32::from(active));
                    }
                },
            );
        };
        run(0.0, true, false);
        run(0.016, true, true);
        run(0.032, false, true);
        run(0.048, false, false);
    }
}
