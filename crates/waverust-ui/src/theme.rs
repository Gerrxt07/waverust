use eframe::egui::{Color32, CornerRadius, Margin, Stroke, Visuals};
use waverust_core::{Preferences, Theme};

pub fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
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
        let dark = preferences.theme == Theme::Dark;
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
        Self {
            dark,
            canvas: color(colors.background),
            recessed: color(recessed),
            panel: color(panel),
            chrome: color(chrome),
            elevated: color(elevated),
            button: color(button),
            border: color(border),
            hairline: color(hairline),
            text: color(text),
            muted: color(muted),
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
        visuals.window_fill = self.chrome;
        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        visuals.window_corner_radius = CornerRadius::same(6);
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
        widgets.noninteractive.bg_fill = self.chrome;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.hairline);
        widgets.noninteractive.fg_stroke.color = self.muted;
        widgets.inactive.bg_fill = self.button;
        widgets.inactive.weak_bg_fill = self.button;
        widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.hairline);
        widgets.inactive.fg_stroke.color = self.text;
        widgets.hovered.bg_fill = selected;
        widgets.hovered.weak_bg_fill = selected;
        widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.accent);
        widgets.hovered.fg_stroke.color = self.text;
        widgets.active.bg_fill = self.panel.lerp_to_gamma(self.accent, 0.34);
        widgets.active.weak_bg_fill = self.panel.lerp_to_gamma(self.accent, 0.34);
        widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        widgets.active.fg_stroke.color = self.text;
        for style in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            style.corner_radius = CornerRadius::same(4);
        }
        visuals
    }

    pub fn card_frame(&self) -> eframe::egui::Frame {
        eframe::egui::Frame::new()
            .fill(self.chrome)
            .stroke(Stroke::new(1.0_f32, self.hairline))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(10))
    }

    pub fn readout_frame(&self) -> eframe::egui::Frame {
        eframe::egui::Frame::new()
            .fill(self.recessed)
            .stroke(Stroke::new(1.0_f32, self.hairline))
            .corner_radius(CornerRadius::same(4))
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
