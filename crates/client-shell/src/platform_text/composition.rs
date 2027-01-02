//! Input method composition, such as Japanese conversion, for every text field.
//!
//! Committed text becomes typed text, which each editor already accepts. Keys the input method
//! itself uses while composing never reach the game, so the Enter that confirms a conversion
//! does not also send the chat line.

use bevy::{
    ecs::message::MessageCursor,
    input::{
        ButtonState,
        keyboard::{Key, KeyCode, KeyboardInput, NativeKey, NativeKeyCode},
    },
    prelude::*,
    window::{Ime, PrimaryWindow, WindowEvent},
};

use crate::ui_resources::{self, UiPresentationResource};

/// Rewrites this frame's input method events before Bevy splits the ordered stream.
pub(crate) fn route_composition(
    mut events: ResMut<Messages<WindowEvent>>,
    mut cursor: Local<MessageCursor<WindowEvent>>,
    mut composing: Local<String>,
    windows: Query<&Window, With<PrimaryWindow>>,
    presentation: Option<ResMut<UiPresentationResource>>,
) {
    let enabled = windows
        .single()
        .is_ok_and(|window| window.focused && window.ime_enabled);
    // Reading mutably marks nothing, and an idle frame has no events.
    for event in cursor.read_mut(events.bypass_change_detection()) {
        route(event, enabled, &mut composing);
    }
    if !enabled {
        composing.clear();
    }
    if let Some(mut presentation) = presentation {
        ui_resources::update(&mut presentation, |view| view.set_composition(&composing));
    }
}

/// Applies one event to the text being composed, replacing what editors must see differently.
fn route(event: &mut WindowEvent, enabled: bool, composing: &mut String) {
    match event {
        WindowEvent::Ime(Ime::Preedit { value, .. }) if enabled => {
            value.clone_into(composing);
        }
        WindowEvent::Ime(Ime::Commit { window, value }) if enabled => {
            composing.clear();
            *event = typed(*window, std::mem::take(value)).into();
        }
        WindowEvent::Ime(Ime::Disabled { .. }) => composing.clear(),
        WindowEvent::KeyboardInput(input)
            if input.state == ButtonState::Pressed && input_method_key(input, composing) =>
        {
            // A release of a key that is not down does nothing.
            *input = KeyboardInput {
                key_code: KeyCode::Unidentified(NativeKeyCode::Unidentified),
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                state: ButtonState::Released,
                text: None,
                repeat: false,
                window: input.window,
            };
        }
        _ => {}
    }
}

/// Whether a press belongs to the input method: Windows names such keys `Process`, and a
/// hardware keyboard on iOS also reports the keys that edit a composition.
fn input_method_key(input: &KeyboardInput, composing: &str) -> bool {
    input.logical_key == Key::Process
        || !composing.is_empty()
            && input.text.is_none()
            && !matches!(input.key_code, KeyCode::Unidentified(_))
}

/// Text that arrived without a physical key.
pub(crate) fn typed(window: Entity, text: String) -> KeyboardInput {
    KeyboardInput {
        key_code: KeyCode::Unidentified(NativeKeyCode::Unidentified),
        logical_key: Key::Character(text.as_str().into()),
        state: ButtonState::Pressed,
        text: Some(text.as_str().into()),
        repeat: false,
        window,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key_code: KeyCode, logical_key: Key) -> WindowEvent {
        KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
        .into()
    }

    fn preedit(value: &str) -> WindowEvent {
        WindowEvent::Ime(Ime::Preedit {
            window: Entity::PLACEHOLDER,
            value: value.into(),
            cursor: None,
        })
    }

    fn commit(value: &str) -> WindowEvent {
        WindowEvent::Ime(Ime::Commit {
            window: Entity::PLACEHOLDER,
            value: value.into(),
        })
    }

    /// The text and key an editor sees for `event`.
    fn seen(mut event: WindowEvent, enabled: bool, composing: &mut String) -> Option<String> {
        route(&mut event, enabled, composing);
        match event {
            WindowEvent::KeyboardInput(input) if input.state == ButtonState::Pressed => Some(
                input
                    .text
                    .map_or_else(|| format!("{:?}", input.key_code), |text| text.to_string()),
            ),
            _ => None,
        }
    }

    /// A Windows conversion types only its result, and its keys never act on the editor.
    #[test]
    fn conversion_types_only_the_committed_text() {
        let mut composing = String::new();
        let process = |code| key(code, Key::Process);
        assert_eq!(seen(process(KeyCode::KeyN), true, &mut composing), None);
        assert_eq!(seen(preedit("に"), true, &mut composing), None);
        assert_eq!(composing, "に");
        assert_eq!(
            seen(process(KeyCode::Backspace), true, &mut composing),
            None
        );
        assert_eq!(seen(process(KeyCode::Enter), true, &mut composing), None);
        assert_eq!(seen(preedit(""), true, &mut composing), None);
        assert_eq!(
            seen(commit("日本語！"), true, &mut composing).as_deref(),
            Some("日本語！")
        );
        assert!(composing.is_empty());
        assert_eq!(
            seen(key(KeyCode::Enter, Key::Enter), true, &mut composing).as_deref(),
            Some("Enter"),
            "the next Enter is the editor's own"
        );
    }

    #[test]
    fn hardware_keys_stay_with_an_open_composition() {
        let mut composing = String::from("にほん");
        assert_eq!(
            seen(key(KeyCode::Enter, Key::Enter), true, &mut composing),
            None
        );
        composing.clear();
        assert!(seen(key(KeyCode::Enter, Key::Enter), true, &mut composing).is_some());
    }

    /// Without a text field nothing composes and a late commit types nothing.
    #[test]
    fn gameplay_ignores_input_method_text() {
        let mut composing = String::new();
        assert_eq!(seen(preedit("に"), false, &mut composing), None);
        assert!(composing.is_empty());
        assert_eq!(seen(commit("/"), false, &mut composing), None);
    }
}
