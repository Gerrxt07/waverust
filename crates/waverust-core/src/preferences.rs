use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Action {
    Import,
    Open,
    OpenRelink,
    Recover,
    Save,
    SaveAs,
    SavePortable,
    Export,
    New,
    Play,
    Stop,
    AddTrack,
    RemoveTrack,
    Split,
    MergeClips,
    SeparateStems,
    SampleBuilder,
    TrimStart,
    TrimEnd,
    Delete,
    Copy,
    Paste,
    Duplicate,
    Undo,
    Redo,
    Analyze,
    Spectrogram,
    SetBeat,
    Snap,
    Settings,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Cut,
    Crop,
    RippleDelete,
    ClearRange,
    RangeTool,
    NudgeLeft,
    NudgeRight,
    NudgeBack,
    NudgeForward,
}

impl Action {
    pub const ALL: [Self; 42] = [
        Self::Import,
        Self::Open,
        Self::OpenRelink,
        Self::Recover,
        Self::Save,
        Self::SaveAs,
        Self::SavePortable,
        Self::Export,
        Self::New,
        Self::Play,
        Self::Stop,
        Self::AddTrack,
        Self::RemoveTrack,
        Self::Split,
        Self::MergeClips,
        Self::SeparateStems,
        Self::SampleBuilder,
        Self::TrimStart,
        Self::TrimEnd,
        Self::Delete,
        Self::Copy,
        Self::Paste,
        Self::Duplicate,
        Self::Undo,
        Self::Redo,
        Self::Analyze,
        Self::Spectrogram,
        Self::SetBeat,
        Self::Snap,
        Self::Settings,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::ZoomFit,
        Self::Cut,
        Self::Crop,
        Self::RippleDelete,
        Self::ClearRange,
        Self::RangeTool,
        Self::NudgeLeft,
        Self::NudgeRight,
        Self::NudgeBack,
        Self::NudgeForward,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Import => "Import audio",
            Self::Open => "Open project",
            Self::OpenRelink => "Open and relink audio",
            Self::Recover => "Recover latest autosave",
            Self::Save => "Save project",
            Self::SaveAs => "Save project as",
            Self::SavePortable => "Save portable copy",
            Self::Export => "Export Audio…",
            Self::New => "New project",
            Self::Play => "Play / Pause",
            Self::Stop => "Stop / Return to start",
            Self::AddTrack => "Add track",
            Self::RemoveTrack => "Remove track",
            Self::Split => "Split at playhead",
            Self::MergeClips => "Merge clips",
            Self::SeparateStems => "Separate into stems",
            Self::SampleBuilder => "Sample Builder…",
            Self::TrimStart => "Trim start to playhead",
            Self::TrimEnd => "Trim end to playhead",
            Self::Delete => "Delete clip",
            Self::Copy => "Copy clip",
            Self::Paste => "Paste clip",
            Self::Duplicate => "Duplicate clip",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::Spectrogram => "Source spectrogram",
            Self::Analyze => "Detect tempo",
            Self::SetBeat => "Set beat at playhead",
            Self::Snap => "Toggle snapping",
            Self::Settings => "Settings",
            Self::ZoomIn => "Zoom in",
            Self::ZoomOut => "Zoom out",
            Self::ZoomFit => "Fit selection or project",
            Self::Cut => "Cut selection",
            Self::Crop => "Keep selected range",
            Self::RippleDelete => "Ripple delete range",
            Self::ClearRange => "Clear time selection",
            Self::RangeTool => "Switch Move / Select tool",
            Self::NudgeLeft => "Nudge left 1 ms",
            Self::NudgeRight => "Nudge right 1 ms",
            Self::NudgeBack => "Nudge left 10 ms",
            Self::NudgeForward => "Nudge right 10 ms",
        }
    }

    fn default_binding(self) -> Option<Binding> {
        let (key, command, shift) = match self {
            Self::Import => ("I", true, false),
            Self::Open => ("O", true, false),
            Self::Save => ("S", true, false),
            Self::SaveAs => ("S", true, true),
            Self::Export => ("E", true, false),
            Self::New => ("N", true, false),
            Self::Play => ("Space", false, false),
            Self::Stop => ("Home", false, false),
            Self::AddTrack => ("T", true, false),
            Self::Split => ("S", false, false),
            Self::Delete => ("Delete", false, false),
            Self::Copy => ("C", true, false),
            Self::Cut => ("X", true, false),
            Self::ClearRange => ("Escape", false, false),
            Self::RangeTool => ("M", false, false),
            Self::NudgeLeft => ("Left", false, false),
            Self::NudgeRight => ("Right", false, false),
            Self::NudgeBack => ("Left", false, true),
            Self::NudgeForward => ("Right", false, true),
            Self::Paste => ("V", true, false),
            Self::Duplicate => ("D", true, false),
            Self::Undo => ("Z", true, false),
            Self::Redo => ("Z", true, true),
            Self::Snap => ("G", false, false),
            Self::Settings => ("Comma", true, false),
            Self::ZoomIn => ("Equals", false, false),
            Self::ZoomOut => ("Minus", false, false),
            _ => return None,
        };
        Some(Binding::from_parts(key, command, false, false, shift))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    key: String,
    command: bool,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

impl Binding {
    pub fn from_parts(
        key: impl Into<String>,
        command: bool,
        ctrl: bool,
        alt: bool,
        shift: bool,
    ) -> Self {
        Self {
            key: key.into(),
            command,
            ctrl,
            alt,
            shift,
        }
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub const fn command(&self) -> bool {
        self.command
    }

    pub const fn ctrl(&self) -> bool {
        self.ctrl
    }

    pub const fn alt(&self) -> bool {
        self.alt
    }

    pub const fn shift(&self) -> bool {
        self.shift
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoomAnchor {
    #[default]
    Playhead,
    Pointer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    German,
}

impl Language {
    pub fn text<'a>(self, english: &'a str, german: &'a str) -> &'a str {
        match self {
            Self::English => english,
            Self::German => german,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Light,
    Dark,
    Midnight,
    Forest,
    Sand,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub accent: [u8; 3],
    pub background: [u8; 3],
    pub grid: [u8; 3],
    pub playhead: [u8; 3],
}

impl Theme {
    pub const ALL: [Self; 5] = [
        Self::Light,
        Self::Dark,
        Self::Midnight,
        Self::Forest,
        Self::Sand,
    ];

    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark | Self::Midnight | Self::Forest)
    }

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
            Self::Midnight => Appearance {
                accent: [133, 162, 255],
                background: [23, 29, 47],
                grid: [67, 87, 128],
                playhead: [255, 180, 122],
            },
            Self::Forest => Appearance {
                accent: [130, 212, 171],
                background: [27, 40, 35],
                grid: [73, 104, 88],
                playhead: [240, 181, 111],
            },
            Self::Sand => Appearance {
                accent: [139, 77, 42],
                background: [249, 242, 229],
                grid: [197, 177, 154],
                playhead: [174, 54, 51],
            },
        }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Theme::Light.colors()
    }
}

fn deserialize_shortcuts<'de, D>(deserializer: D) -> Result<BTreeMap<Action, Binding>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let stored = BTreeMap::<String, Binding>::deserialize(deserializer)?;
    let mut shortcuts = BTreeMap::new();
    for (name, binding) in stored {
        let deserializer =
            serde::de::value::StringDeserializer::<serde::de::value::Error>::new(name);
        if let Ok(action) = Action::deserialize(deserializer) {
            shortcuts.insert(action, binding);
        }
    }
    Ok(shortcuts)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    #[serde(deserialize_with = "deserialize_shortcuts")]
    pub shortcuts: BTreeMap<Action, Binding>,
    pub theme: Theme,
    pub language: Language,
    #[serde(flatten)]
    pub light_colors: Appearance,
    pub dark_colors: Appearance,
    pub theme_colors: BTreeMap<Theme, Appearance>,
    pub show_beat_grid: bool,
    pub single_track_stems: bool,
    pub show_playback_meter: bool,
    pub follow_playhead_on_play: bool,
    pub detect_import_tempo: bool,
    pub snap: bool,
    pub snap_to_beat: bool,
    pub snap_to_bar: bool,
    pub snap_to_clip_edges: bool,
    pub snap_to_transients: bool,
    pub daw_mode: bool,
    pub sample_folders: Vec<std::path::PathBuf>,
    pub auto_overlap: bool,
    pub auto_crossfade: bool,
    pub drag_drop: bool,
    pub cancel_drop_on_track_list: bool,
    pub track_reorder: bool,
    pub animations: bool,
    pub zoom_anchor: ZoomAnchor,
    pub output_device: Option<String>,
    pub audio_buffer_frames: Option<u32>,
    pub loop_playback: bool,
    pub master_db: f32,
    pub metronome: bool,
    pub metronome_db: f32,
    pub autosave: bool,
    pub history_limit: usize,
    pub audio_cache_mib: usize,
    pub project_backups: bool,
    #[serde(default)]
    fine_move_shortcuts: bool,
    #[serde(default)]
    move_tool_shortcut: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            shortcuts: Action::ALL
                .into_iter()
                .filter_map(|a| Some((a, a.default_binding()?)))
                .collect(),
            theme: Theme::Light,
            language: Language::English,
            light_colors: Theme::Light.colors(),
            dark_colors: Theme::Dark.colors(),
            theme_colors: BTreeMap::new(),
            show_beat_grid: true,
            single_track_stems: true,
            show_playback_meter: true,
            follow_playhead_on_play: true,
            detect_import_tempo: true,
            snap: true,
            snap_to_beat: true,
            snap_to_bar: false,
            snap_to_clip_edges: true,
            snap_to_transients: true,
            daw_mode: false,
            sample_folders: Vec::new(),
            auto_overlap: true,
            auto_crossfade: true,
            drag_drop: true,
            cancel_drop_on_track_list: true,
            track_reorder: true,
            animations: true,
            zoom_anchor: ZoomAnchor::default(),
            output_device: None,
            audio_buffer_frames: None,
            loop_playback: false,
            master_db: 0.0,
            metronome: false,
            metronome_db: -12.0,
            autosave: true,
            history_limit: 64,
            audio_cache_mib: 32,
            project_backups: false,
            fine_move_shortcuts: true,
            move_tool_shortcut: true,
        }
    }
}

impl Preferences {
    pub fn colors(&self) -> Appearance {
        match self.theme {
            Theme::Light => self.light_colors,
            Theme::Dark => self.dark_colors,
            preset => self
                .theme_colors
                .get(&preset)
                .copied()
                .unwrap_or_else(|| preset.colors()),
        }
    }

    pub fn colors_mut(&mut self) -> &mut Appearance {
        match self.theme {
            Theme::Light => &mut self.light_colors,
            Theme::Dark => &mut self.dark_colors,
            preset => self
                .theme_colors
                .entry(preset)
                .or_insert_with(|| preset.colors()),
        }
    }

    pub fn migrate(&mut self) {
        self.sample_folders.retain(|path| path.is_absolute());
        self.sample_folders.truncate(64);
        self.history_limit = self.history_limit.min(256);
        self.audio_cache_mib = self.audio_cache_mib.clamp(1, 256);
        if !(-60.0..=0.0).contains(&self.metronome_db) {
            self.metronome_db = -12.0;
        }
        if !(-60.0..=0.0).contains(&self.master_db) {
            self.master_db = 0.0;
        }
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
        if !self.move_tool_shortcut {
            let previous = Binding::from_parts("R", false, false, false, false);
            let current = Action::RangeTool.default_binding();
            if self.shortcuts.get(&Action::RangeTool) == Some(&previous)
                && let Some(binding) = current
                && !self.shortcuts.values().any(|existing| existing == &binding)
            {
                self.shortcuts.insert(Action::RangeTool, binding);
            }
            self.move_tool_shortcut = true;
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
    fn new_preferences_keep_legacy_defaults_and_preset_colors_round_trip() {
        let mut prefs: Preferences = serde_json::from_str(r#"{"theme":"Dark"}"#).unwrap();
        assert_eq!(prefs.language, Language::English);
        assert!(prefs.show_beat_grid && prefs.show_playback_meter);
        assert!(prefs.follow_playhead_on_play && prefs.detect_import_tempo);
        let dark = prefs.colors().accent;

        prefs.language = Language::German;
        prefs.theme = Theme::Forest;
        prefs.colors_mut().accent = [10, 20, 30];
        prefs.theme = Theme::Sand;
        prefs.show_beat_grid = false;
        let stored = serde_json::to_string(&prefs).unwrap();
        let mut reopened: Preferences = serde_json::from_str(&stored).unwrap();
        assert_eq!(reopened.language, Language::German);
        assert!(!reopened.show_beat_grid);
        assert_eq!(reopened.colors().accent, Theme::Sand.colors().accent);
        reopened.theme = Theme::Forest;
        assert_eq!(reopened.colors().accent, [10, 20, 30]);
        reopened.theme = Theme::Dark;
        assert_eq!(reopened.colors().accent, dark);
    }

    #[test]
    fn legacy_move_shortcut_migrates_without_overwriting_custom_bindings() {
        let old = Binding::from_parts("R", false, false, false, false);
        let new = Action::RangeTool.default_binding().unwrap();
        let mut prefs = Preferences::default();
        assert_eq!(prefs.shortcuts.get(&Action::RangeTool), Some(&new));
        prefs.move_tool_shortcut = false;
        prefs.shortcuts.insert(Action::RangeTool, old.clone());
        prefs.migrate();
        assert_eq!(prefs.shortcuts.get(&Action::RangeTool), Some(&new));

        prefs.move_tool_shortcut = false;
        prefs.shortcuts.insert(Action::RangeTool, old.clone());
        prefs.shortcuts.insert(Action::Import, new);
        prefs.migrate();
        assert_eq!(prefs.shortcuts.get(&Action::RangeTool), Some(&old));
    }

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

    #[test]
    fn editing_workflow_preferences_default_and_round_trip() {
        let mut preferences: Preferences = serde_json::from_str("{}").unwrap();
        assert!(preferences.snap);
        assert!(preferences.snap_to_beat);
        assert!(preferences.snap_to_clip_edges);
        assert!(preferences.auto_overlap);
        assert!(preferences.auto_crossfade);
        assert!(preferences.drag_drop);
        assert!(preferences.cancel_drop_on_track_list);
        assert!(preferences.track_reorder);
        assert!(preferences.animations);
        preferences.snap_to_beat = false;
        preferences.snap_to_clip_edges = false;
        preferences.auto_overlap = false;
        preferences.auto_crossfade = false;
        preferences.drag_drop = false;
        preferences.cancel_drop_on_track_list = false;
        preferences.track_reorder = false;
        preferences.animations = false;
        let saved = serde_json::to_string(&preferences).unwrap();
        let reopened: Preferences = serde_json::from_str(&saved).unwrap();
        assert!(!reopened.snap_to_beat);
        assert!(!reopened.snap_to_clip_edges);
        assert!(!reopened.auto_overlap);
        assert!(!reopened.auto_crossfade);
        assert!(!reopened.drag_drop);
        assert!(!reopened.cancel_drop_on_track_list);
        assert!(!reopened.track_reorder);
        assert!(!reopened.animations);
    }

    #[test]
    fn legacy_sample_preferences_still_load_and_are_dropped() {
        let mut saved = serde_json::to_value(Preferences::default()).unwrap();
        let shortcuts = saved["shortcuts"].as_object_mut().unwrap();
        shortcuts.insert(
            "Library".into(),
            serde_json::json!({"key": "L", "command": true, "ctrl": false, "alt": false, "shift": false}),
        );
        shortcuts.insert(
            "Insert".into(),
            serde_json::json!({"key": "Enter", "command": false, "ctrl": false, "alt": false, "shift": false}),
        );
        shortcuts.insert(
            "Preview".into(),
            serde_json::json!({"key": "P", "command": true, "ctrl": false, "alt": false, "shift": false}),
        );
        saved["folder"] = serde_json::json!("/tmp/samples");
        let preferences: Preferences = serde_json::from_value(saved).unwrap();
        assert_eq!(
            preferences.shortcuts.len(),
            Preferences::default().shortcuts.len()
        );
        assert!(preferences.shortcuts.contains_key(&Action::Snap));
        assert!(preferences.shortcuts.keys().all(|action| {
            !matches!(
                action.label(),
                "Choose sample folder" | "Insert selected sample" | "Preview selected sample"
            )
        }));
        let resaved = serde_json::to_string(&preferences).unwrap();
        assert!(!resaved.contains("\"folder\":"));
        assert!(!resaved.contains("Library"));
        assert!(!resaved.contains("Insert"));
        assert!(!resaved.contains("Preview"));
    }
}
