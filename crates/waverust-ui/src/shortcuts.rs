use eframe::egui::{self, Key, Modifiers};
use std::collections::BTreeMap;
use waverust_core::{Action, Binding};

pub fn binding_from_egui(key: Key, mods: Modifiers) -> Binding {
    Binding::from_parts(
        key.name(),
        mods.command,
        mods.ctrl && (!mods.command || mods.mac_cmd),
        mods.alt,
        mods.shift,
    )
}

pub fn format_binding(ctx: &egui::Context, binding: &Binding) -> String {
    Key::from_name(binding.key()).map_or_else(
        || binding.key().to_owned(),
        |key| {
            ctx.format_shortcut(&egui::KeyboardShortcut::new(
                Modifiers {
                    command: binding.command(),
                    ctrl: binding.ctrl(),
                    alt: binding.alt(),
                    shift: binding.shift(),
                    ..Modifiers::NONE
                },
                key,
            ))
        },
    )
}

fn event_binding(event: &egui::Event) -> Option<Binding> {
    match event {
        egui::Event::Key {
            key,
            modifiers,
            pressed: true,
            repeat: false,
            ..
        } => Some(binding_from_egui(*key, *modifiers)),
        // egui-winit consumes these key presses and forwards clipboard events instead.
        egui::Event::Copy => Some(binding_from_egui(Key::C, Modifiers::COMMAND)),
        egui::Event::Cut => Some(binding_from_egui(Key::X, Modifiers::COMMAND)),
        // The backend emits Paste only when the system clipboard has text. A key release
        // still arrives, so use that for audio paste and avoid firing twice when text exists.
        egui::Event::Key {
            key: Key::V,
            modifiers,
            pressed: false,
            ..
        } if modifiers.command => Some(binding_from_egui(Key::V, *modifiers)),
        _ => None,
    }
}

pub fn pressed(ctx: &egui::Context) -> Option<Binding> {
    ctx.input(|input| input.events.iter().find_map(event_binding))
}

pub fn editor_action(ctx: &egui::Context, shortcuts: &BTreeMap<Action, Binding>) -> Option<Action> {
    if ctx.wants_keyboard_input() {
        return None;
    }
    ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(event_binding)
            .find_map(|binding| {
                shortcuts
                    .iter()
                    .find_map(|(&action, shortcut)| (*shortcut == binding).then_some(action))
                    .or_else(|| {
                        for (key, action) in [(Key::C, Action::Copy), (Key::V, Action::Paste)] {
                            if binding == binding_from_egui(key, Modifiers::NONE)
                                && shortcuts.get(&action)
                                    == Some(&binding_from_egui(key, Modifiers::COMMAND))
                            {
                                return Some(action);
                            }
                        }
                        None
                    })
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use waverust_core::Preferences;

    #[test]
    fn native_clipboard_keys_and_bare_c_v_reach_clip_actions() {
        let ctx = egui::Context::default();
        let prefs = Preferences::default();
        let command = Modifiers {
            ctrl: true,
            command: true,
            ..Modifiers::NONE
        };
        let key = |key, pressed, modifiers| egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        };
        let run = |events, expected| {
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    assert_eq!(editor_action(ctx, &prefs.shortcuts), expected);
                },
            );
        };
        run(vec![egui::Event::Copy], Some(Action::Copy));
        run(vec![egui::Event::Cut], Some(Action::Cut));
        run(vec![key(Key::V, false, command)], Some(Action::Paste));
        run(vec![egui::Event::Paste("system text".into())], None);
        run(vec![key(Key::V, false, command)], Some(Action::Paste));
        run(vec![key(Key::C, true, Modifiers::NONE)], Some(Action::Copy));
        run(
            vec![key(Key::V, true, Modifiers::NONE)],
            Some(Action::Paste),
        );
        run(vec![key(Key::V, false, Modifiers::NONE)], None);
    }

    #[test]
    fn clipboard_events_are_left_to_the_focused_text_field() {
        let ctx = egui::Context::default();
        let prefs = Preferences::default();
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Copy],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut name = "Track name".to_owned();
                    ui.text_edit_singleline(&mut name).request_focus();
                });
                assert!(ctx.wants_keyboard_input());
                assert_eq!(editor_action(ctx, &prefs.shortcuts), None);
            },
        );
    }

    #[test]
    fn all_default_shortcut_key_names_map_to_egui_keys() {
        let prefs = Preferences::default();
        for binding in prefs.shortcuts.values() {
            assert!(
                Key::from_name(binding.key()).is_some(),
                "unrecognized egui key name: {}",
                binding.key()
            );
        }
    }
}
