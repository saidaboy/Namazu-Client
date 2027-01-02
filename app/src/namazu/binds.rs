//! Names real keys, mouse buttons and controller buttons as saved binds.

use bevy::{input::keyboard::NativeKeyCode, prelude::*};
use client_shell::physical_input::{PLATFORM_BACK, TRANSLATED_GAMEPAD_BUTTONS, keyboard_usage};
use client_ui::ui_runtime::presentation::namazu::binds::{
    KeyBind, NAMED_KEYS, NATIVE_KEYS, OTHER_PAD_BUTTONS, PadBind, RARE_KEYS,
};

use crate::semantic_controls::physical::{LEFT_TRIGGER_CODE, RIGHT_TRIGGER_CODE};

/// USB usages of keys the game's own key table leaves out, mostly Japanese ones.
const EXTRA_USAGES: [(KeyCode, u32); 13] = [
    (KeyCode::AudioVolumeMute, 0x7f),
    (KeyCode::AudioVolumeUp, 0x80),
    (KeyCode::AudioVolumeDown, 0x81),
    (KeyCode::IntlRo, 0x87),
    (KeyCode::KanaMode, 0x88),
    (KeyCode::IntlYen, 0x89),
    (KeyCode::Convert, 0x8a),
    (KeyCode::NonConvert, 0x8b),
    (KeyCode::Lang1, 0x90),
    (KeyCode::Lang2, 0x91),
    (KeyCode::Lang3, 0x92),
    (KeyCode::Lang4, 0x93),
    (KeyCode::Lang5, 0x94),
];

/// The keys behind `NAMED_KEY_LABELS`, in the same order.
pub(super) const NAMED: [KeyCode; 30] = [
    KeyCode::MediaPlayPause,
    KeyCode::MediaStop,
    KeyCode::MediaTrackNext,
    KeyCode::MediaTrackPrevious,
    KeyCode::MediaSelect,
    KeyCode::BrowserBack,
    KeyCode::BrowserForward,
    KeyCode::BrowserRefresh,
    KeyCode::BrowserStop,
    KeyCode::BrowserSearch,
    KeyCode::BrowserFavorites,
    KeyCode::BrowserHome,
    KeyCode::LaunchMail,
    KeyCode::LaunchApp2,
    KeyCode::LaunchApp1,
    KeyCode::Power,
    KeyCode::Sleep,
    KeyCode::WakeUp,
    KeyCode::Fn,
    KeyCode::FnLock,
    KeyCode::Eject,
    KeyCode::Help,
    KeyCode::Copy,
    KeyCode::Cut,
    KeyCode::Paste,
    KeyCode::Undo,
    KeyCode::Again,
    KeyCode::Find,
    KeyCode::Open,
    KeyCode::Select,
];

/// Every key has a bind, even one only the operating system can name.
pub(super) fn key_bind(key: KeyCode) -> KeyBind {
    if let Some(usage) = keyboard_usage(key) {
        return KeyBind::Key(u32::from(usage));
    }
    if let Some((_, usage)) = EXTRA_USAGES.iter().find(|(extra, _)| *extra == key) {
        return KeyBind::Key(*usage);
    }
    if let Some(index) = NAMED.iter().position(|named| *named == key) {
        return KeyBind::Key(NAMED_KEYS + index as u32);
    }
    let native = match key {
        KeyCode::Unidentified(NativeKeyCode::Windows(code) | NativeKeyCode::MacOS(code)) => {
            Some(u32::from(code))
        }
        KeyCode::Unidentified(NativeKeyCode::Android(code) | NativeKeyCode::Xkb(code)) => {
            Some(code)
        }
        _ => None,
    };
    KeyBind::Key(match native {
        Some(code) => NATIVE_KEYS + code.min(RARE_KEYS - NATIVE_KEYS - 1),
        // FNV-1a over the key's name keeps one number for it between runs.
        None => {
            format!("{key:?}")
                .bytes()
                .fold(0x811c_9dc5_u32, |hash, byte| {
                    (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
                })
                | RARE_KEYS
        }
    })
}

/// The bind of a mouse button, except the one phones use for their Back gesture.
pub(super) fn mouse_bind(button: MouseButton) -> Option<KeyBind> {
    Some(KeyBind::Mouse(match button {
        PLATFORM_BACK => return None,
        MouseButton::Left => 1,
        MouseButton::Right => 2,
        MouseButton::Middle => 3,
        MouseButton::Back => 4,
        MouseButton::Forward => 5,
        // Buttons past Forward count on from five.
        MouseButton::Other(raw) => raw.saturating_add(1),
    }))
}

/// The bind of a controller button, triggers included.
pub(super) fn pad_bind(button: GamepadButton) -> Option<PadBind> {
    let translated = TRANSLATED_GAMEPAD_BUTTONS
        .iter()
        .find(|(_, known)| *known == button)
        .map(|(code, _)| u16::from(*code));
    translated
        .or(match button {
            GamepadButton::LeftTrigger2 => Some(u16::from(LEFT_TRIGGER_CODE)),
            GamepadButton::RightTrigger2 => Some(u16::from(RIGHT_TRIGGER_CODE)),
            GamepadButton::Mode => Some(17),
            GamepadButton::C => Some(18),
            GamepadButton::Z => Some(19),
            GamepadButton::Other(raw) => {
                let raw = u16::try_from(raw).unwrap_or(u16::MAX);
                Some(OTHER_PAD_BUTTONS.saturating_add(raw))
            }
            _ => None,
        })
        .map(PadBind)
}

/// Controller buttons down this frame, and those that were not down the frame before.
#[derive(Resource, Default)]
pub(super) struct PadButtons {
    held: Vec<PadBind>,
    pressed: Vec<PadBind>,
}

impl PadButtons {
    pub(super) fn held(&self, bind: PadBind) -> bool {
        self.held.contains(&bind)
    }

    pub(super) fn pressed(&self, bind: PadBind) -> bool {
        self.pressed.contains(&bind)
    }

    pub(super) fn first_pressed(&self) -> Option<PadBind> {
        self.pressed.first().copied()
    }

    fn sample(&mut self, held: Vec<PadBind>) {
        self.pressed = held
            .iter()
            .copied()
            .filter(|bind| !self.held.contains(bind))
            .collect();
        self.held = held;
    }
}

/// How far a trigger that only reports its pull counts as pressed.
const TRIGGER_PRESS: f32 = 0.5;

pub(super) fn sample_pads(gamepads: Query<&Gamepad>, mut pads: ResMut<PadButtons>) {
    if gamepads.is_empty() && pads.held.is_empty() && pads.pressed.is_empty() {
        return;
    }
    let mut held = Vec::new();
    for gamepad in &gamepads {
        held.extend(gamepad.get_pressed().filter_map(|button| pad_bind(*button)));
        for trigger in [GamepadButton::LeftTrigger2, GamepadButton::RightTrigger2] {
            if gamepad
                .get(trigger)
                .is_some_and(|pull| pull > TRIGGER_PRESS)
            {
                held.extend(pad_bind(trigger));
            }
        }
    }
    held.sort_unstable_by_key(|bind| bind.0);
    held.dedup();
    pads.sample(held);
}
