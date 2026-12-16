use eframe::egui::{self, Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Action {
    Import,
    Open,
    Save,
    SaveAs,
    Export,
    New,
    Play,
    Stop,
    AddTrack,
    RemoveTrack,
    Split,
    TrimStart,
    TrimEnd,
    Delete,
    Copy,
    Paste,
    Duplicate,
    Undo,
    Redo,
    Analyze,
    SetBeat,
    Snap,
    Settings,
    Library,
    Insert,
    Preview,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Cut,
    Crop,
    RippleDelete,
    ClearRange,
    RangeTool,
    Mode,
    LoadKit,
    BeatSample,
    PlaceBeat,
    NudgeLeft,
    NudgeRight,
    NudgeBack,
    NudgeForward,
}

impl Action {
    pub const ALL: [Self; 42] = [
        Self::Import,
        Self::Open,
        Self::Save,
        Self::SaveAs,
        Self::Export,
        Self::New,
        Self::Play,
        Self::Stop,
        Self::AddTrack,
        Self::RemoveTrack,
        Self::Split,
        Self::TrimStart,
        Self::TrimEnd,
        Self::Delete,
        Self::Copy,
        Self::Paste,
        Self::Duplicate,
        Self::Undo,
        Self::Redo,
        Self::Analyze,
        Self::SetBeat,
        Self::Snap,
        Self::Settings,
        Self::Library,
        Self::Insert,
        Self::Preview,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::ZoomFit,
        Self::Cut,
        Self::Crop,
        Self::RippleDelete,
        Self::ClearRange,
        Self::RangeTool,
        Self::Mode,
        Self::LoadKit,
        Self::BeatSample,
        Self::PlaceBeat,
        Self::NudgeLeft,
        Self::NudgeRight,
        Self::NudgeBack,
        Self::NudgeForward,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Import => "Import audio",
            Self::Open => "Open project",
            Self::Save => "Save project",
            Self::SaveAs => "Save project as",
            Self::Export => "Export WAV",
            Self::New => "New project",
            Self::Play => "Play / Pause",
            Self::Stop => "Stop / Return to start",
            Self::AddTrack => "Add track",
            Self::RemoveTrack => "Remove track",
            Self::Split => "Split at playhead",
            Self::TrimStart => "Trim start to playhead",
            Self::TrimEnd => "Trim end to playhead",
            Self::Delete => "Delete clip",
            Self::Copy => "Copy clip",
            Self::Paste => "Paste clip",
            Self::Duplicate => "Duplicate clip",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::Analyze => "Detect tempo",
            Self::SetBeat => "Set beat at playhead",
            Self::Snap => "Toggle beat snap",
            Self::Settings => "Settings",
            Self::Library => "Choose sample folder",
            Self::Insert => "Insert selected sample",
            Self::Preview => "Preview selected sample",
            Self::ZoomIn => "Zoom in",
            Self::ZoomOut => "Zoom out",
            Self::ZoomFit => "Fit selection or project",
            Self::Cut => "Cut selection",
            Self::Crop => "Keep selected range",
            Self::RippleDelete => "Ripple delete range",
            Self::ClearRange => "Clear time selection",
            Self::RangeTool => "Switch Move / Select tool",
            Self::Mode => "Switch Editor / Beat Maker",
            Self::LoadKit => "Load drum kit",
            Self::BeatSample => "Add sample to pattern",
            Self::PlaceBeat => "Place pattern in editor",
            Self::NudgeLeft => "Nudge left 1 ms",
            Self::NudgeRight => "Nudge right 1 ms",
            Self::NudgeBack => "Nudge left 10 ms",
            Self::NudgeForward => "Nudge right 10 ms",
        }
    }

    fn default_binding(self) -> Option<Binding> {
        let (key, command, shift) = match self {
            Self::Import => (Key::I, true, false),
            Self::Open => (Key::O, true, false),
            Self::Save => (Key::S, true, false),
            Self::SaveAs => (Key::S, true, true),
            Self::Export => (Key::E, true, false),
            Self::New => (Key::N, true, false),
            Self::Play => (Key::Space, false, false),
            Self::Stop => (Key::Home, false, false),
            Self::AddTrack => (Key::T, true, false),
            Self::Split => (Key::S, false, false),
            Self::Delete => (Key::Delete, false, false),
            Self::Copy => (Key::C, true, false),
            Self::Cut => (Key::X, true, false),
            Self::ClearRange => (Key::Escape, false, false),
            Self::RangeTool => (Key::R, false, false),
            Self::NudgeLeft => (Key::ArrowLeft, false, false),
            Self::NudgeRight => (Key::ArrowRight, false, false),
            Self::NudgeBack => (Key::ArrowLeft, false, true),
            Self::NudgeForward => (Key::ArrowRight, false, true),

            Self::Paste => (Key::V, true, false),
            Self::Duplicate => (Key::D, true, false),
            Self::Undo => (Key::Z, true, false),
            Self::Redo => (Key::Z, true, true),
            Self::Snap => (Key::G, false, false),
            Self::Settings => (Key::Comma, true, false),
            Self::Insert => (Key::Enter, false, false),
            Self::ZoomIn => (Key::Equals, false, false),
            Self::ZoomOut => (Key::Minus, false, false),
            _ => return None,
        };
        Some(Binding::new(
            key,
            Modifiers {
                command,
                shift,
                ..Modifiers::NONE
            },
        ))
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    key: String,
    command: bool,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

impl Binding {
    pub fn new(key: Key, mods: Modifiers) -> Self {
        Self {
            key: key.name().into(),
            command: mods.command,
            ctrl: mods.ctrl && (!mods.command || mods.mac_cmd),
            alt: mods.alt,
            shift: mods.shift,
        }
    }

    pub fn display(&self, ctx: &egui::Context) -> String {
        Key::from_name(&self.key).map_or_else(
            || self.key.clone(),
            |key| {
                ctx.format_shortcut(&egui::KeyboardShortcut::new(
                    Modifiers {
                        command: self.command,
                        ctrl: self.ctrl,
                        alt: self.alt,
                        shift: self.shift,
                        ..Modifiers::NONE
                    },
                    key,
                ))
            },
        )
    }
}

pub fn pressed(ctx: &egui::Context) -> Option<Binding> {
    ctx.input(|input| {
        input.events.iter().find_map(|event| {
            if let egui::Event::Key {
                key,
                modifiers,
                pressed: true,
                repeat: false,
                ..
            } = event
            {
                Some(Binding::new(*key, *modifiers))
            } else {
                None
            }
        })
    })
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoomAnchor {
    #[default]
    Playhead,
    Pointer,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub accent: [u8; 3],
    pub background: [u8; 3],
    pub grid: [u8; 3],
    pub playhead: [u8; 3],
}

impl Theme {
    pub const fn colors(self) -> Appearance {
        match self {
            Self::Light => Appearance {
                accent: [55, 96, 142],
                background: [250, 251, 252],
                grid: [190, 201, 214],
                playhead: [181, 59, 49],
            },
            Self::Dark => Appearance {
                accent: [153, 182, 217],
                background: [48, 51, 58],
                grid: [92, 100, 113],
                playhead: [238, 151, 129],
            },
        }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Theme::Light.colors()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub shortcuts: BTreeMap<Action, Binding>,
    pub folder: Option<PathBuf>,
    pub theme: Theme,
    #[serde(flatten)]
    pub light_colors: Appearance,
    pub dark_colors: Appearance,
    pub snap: bool,
    pub zoom_anchor: ZoomAnchor,
    #[serde(default)]
    fine_move_shortcuts: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            shortcuts: Action::ALL
                .into_iter()
                .filter_map(|a| Some((a, a.default_binding()?)))
                .collect(),
            folder: None,
            theme: Theme::Light,
            light_colors: Theme::Light.colors(),
            dark_colors: Theme::Dark.colors(),
            snap: true,
            zoom_anchor: ZoomAnchor::default(),
            fine_move_shortcuts: true,
        }
    }
}

impl Preferences {
    pub fn colors(&self) -> Appearance {
        match self.theme {
            Theme::Light => self.light_colors,
            Theme::Dark => self.dark_colors,
        }
    }

    pub fn colors_mut(&mut self) -> &mut Appearance {
        match self.theme {
            Theme::Light => &mut self.light_colors,
            Theme::Dark => &mut self.dark_colors,
        }
    }

    pub fn migrate(&mut self) {
        if !self.fine_move_shortcuts {
            for action in [
                Action::NudgeLeft,
                Action::NudgeRight,
                Action::NudgeBack,
                Action::NudgeForward,
            ] {
                if let Some(binding) = action.default_binding()
                    && !self.shortcuts.values().any(|existing| existing == &binding)
                {
                    self.shortcuts.entry(action).or_insert(binding);
                }
            }
            self.fine_move_shortcuts = true;
        }
        let colors = &mut self.light_colors;
        let defaults = Theme::Light.colors();
        for (color, previous, next) in [
            (&mut colors.accent, [105, 224, 192], defaults.accent),
            (&mut colors.background, [21, 25, 34], defaults.background),
            (&mut colors.grid, [49, 59, 76], defaults.grid),
            (&mut colors.playhead, [130, 247, 215], defaults.playhead),
        ] {
            if *color == previous {
                *color = next;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_preferences_default_to_playhead_and_pointer_choice_persists() {
        let mut preferences: Preferences = serde_json::from_str("{}").unwrap();
        assert!(preferences.zoom_anchor == ZoomAnchor::Playhead);
        preferences.zoom_anchor = ZoomAnchor::Pointer;
        let saved = serde_json::to_string(&preferences).unwrap();
        let reopened: Preferences = serde_json::from_str(&saved).unwrap();
        assert!(reopened.zoom_anchor == ZoomAnchor::Pointer);
    }
    #[test]
    fn theme_and_separate_colors_survive_old_preferences_and_restart() {
        let mut preferences: Preferences =
            serde_json::from_str(r#"{"accent":[10,20,30]}"#).unwrap();
        assert!(preferences.theme == Theme::Light);
        assert_eq!(preferences.colors().accent, [10, 20, 30]);
        preferences.theme = Theme::Dark;
        assert_eq!(
            preferences.colors().background,
            Theme::Dark.colors().background
        );
        preferences.colors_mut().accent = [180, 191, 204];
        let saved = serde_json::to_string(&preferences).unwrap();
        let mut reopened: Preferences = serde_json::from_str(&saved).unwrap();
        assert!(reopened.theme == Theme::Dark);
        assert_eq!(reopened.colors().accent, [180, 191, 204]);
        reopened.theme = Theme::Light;
        assert_eq!(reopened.colors().accent, [10, 20, 30]);
    }
}
