use eframe::egui::{self, Key, Modifiers};
use waverust_core::Binding;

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
                Some(binding_from_egui(*key, *modifiers))
            } else {
                None
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use waverust_core::Preferences;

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
