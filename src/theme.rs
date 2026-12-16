use crate::preferences::{Preferences, Theme};
use eframe::egui::{Color32, CornerRadius, Stroke, Visuals};

pub fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub struct Palette {
    pub dark: bool,
    pub canvas: Color32,
    pub panel: Color32,
    pub chrome: Color32,
    pub button: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub grid: Color32,
    pub playhead: Color32,
}

impl Palette {
    pub fn new(preferences: &Preferences) -> Self {
        let colors = preferences.colors();
        let dark = preferences.theme == Theme::Dark;
        let (panel, chrome, button, border, text, muted) = if dark {
            (
                [58, 62, 70],
                [52, 55, 63],
                [68, 73, 82],
                [83, 91, 104],
                [237, 240, 244],
                [184, 192, 204],
            )
        } else {
            (
                [234, 237, 242],
                [246, 248, 251],
                [225, 230, 237],
                [202, 210, 221],
                [30, 42, 57],
                [83, 99, 120],
            )
        };
        Self {
            dark,
            canvas: color(colors.background),
            panel: color(panel),
            chrome: color(chrome),
            button: color(button),
            border: color(border),
            text: color(text),
            muted: color(muted),
            accent: color(colors.accent),
            grid: color(colors.grid),
            playhead: color(colors.playhead),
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
        visuals.window_fill = self.chrome;
        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        visuals.window_corner_radius = CornerRadius::same(5);
        visuals.extreme_bg_color = self.canvas;
        visuals.faint_bg_color = self.panel;
        let selected = self.panel.lerp_to_gamma(self.accent, 0.28);
        visuals.selection.bg_fill = selected;
        visuals.selection.stroke.color = self.text;
        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = self.chrome;
        widgets.noninteractive.bg_stroke.color = self.border;
        widgets.noninteractive.fg_stroke.color = self.muted;
        widgets.inactive.bg_fill = self.button;
        widgets.inactive.weak_bg_fill = self.button;
        widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.border);
        widgets.inactive.fg_stroke.color = self.text;
        widgets.hovered.bg_fill = selected;
        widgets.hovered.weak_bg_fill = selected;
        widgets.hovered.bg_stroke.color = self.accent;
        widgets.hovered.fg_stroke.color = self.text;
        widgets.active.bg_fill = selected;
        widgets.active.weak_bg_fill = selected;
        widgets.active.bg_stroke.color = self.accent;
        widgets.active.fg_stroke.color = self.text;
        for style in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            style.corner_radius = CornerRadius::same(3);
        }
        visuals
    }

    pub fn inactive_track(&self) -> Color32 {
        Color32::from_gray(if self.dark { 130 } else { 145 })
    }

    pub fn on_accent(&self) -> Color32 {
        let [r, g, b, _] = self.accent.to_array();
        let brightness = (u32::from(r) * 2126 + u32::from(g) * 7152 + u32::from(b) * 722) / 10_000;
        if brightness >= 145 {
            Color32::from_rgb(25, 33, 45)
        } else {
            Color32::WHITE
        }
    }
}
