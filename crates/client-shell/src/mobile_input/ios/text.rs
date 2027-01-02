//! The hidden text view behind the game's own text fields.
//!
//! Winit's view accepts only finished characters, so keyboards that convert what was typed,
//! such as Japanese, cannot work with it. A real text view takes their input, and each frame
//! hands the game what changed.

use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
};

use bevy::{
    ecs::system::NonSendMarker,
    input::{
        ButtonState,
        keyboard::{Key, KeyCode, KeyboardInput},
    },
    prelude::*,
    window::{Ime, PrimaryWindow, RawHandleWrapper, WindowEvent},
};
use objc2::{MainThreadMarker, rc::Retained};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSRange, NSString};
use objc2_ui_kit::{
    UITextAutocapitalizationType, UITextAutocorrectionType, UITextInput, UITextInputTraits,
    UITextSmartDashesType, UITextSmartInsertDeleteType, UITextSmartQuotesType,
    UITextSpellCheckingType, UITextView, UIView,
};
use winit::raw_window_handle::RawWindowHandle;

use super::super::ios_text_diff::{IDLE, Typed, read};
use crate::platform_text::composition::typed;

/// A field was focused or tapped again since the last frame.
static REQUESTED: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The view stays on the main thread, where it was made.
    static FIELD: RefCell<Option<Retained<UITextView>>> = const { RefCell::new(None) };
}

/// Opens the software keyboard on the next frame, after winit has run its own request.
pub(crate) fn show_text_input() {
    REQUESTED.store(true, Ordering::Release);
}

/// Gives the text view the keyboard while a game field is focused, and forwards what it typed.
pub(super) fn poll(
    windows: Query<(Entity, &Window, &RawHandleWrapper), With<PrimaryWindow>>,
    mut composing: Local<bool>,
    mut ordered: MessageWriter<WindowEvent>,
    _main_thread: NonSendMarker,
) {
    let (Some(mtm), Ok((window, settings, handle))) = (MainThreadMarker::new(), windows.single())
    else {
        return;
    };
    FIELD.with_borrow_mut(|field| {
        if !settings.ime_enabled {
            REQUESTED.store(false, Ordering::Release);
            *composing = false;
            if let Some(field) = field.as_deref()
                && field.isFirstResponder()
            {
                field.resignFirstResponder();
                idle(field);
            }
            return;
        }
        if REQUESTED.swap(false, Ordering::AcqRel) {
            let RawWindowHandle::UiKit(native) = handle.get_window_handle() else {
                return;
            };
            // SAFETY: the primary window owns this view, accessed on UIKit's main thread.
            let parent = unsafe { native.ui_view.cast::<UIView>().as_ref() };
            let field = field.get_or_insert_with(|| text_view(mtm));
            if field.superview().is_none() {
                parent.addSubview(field);
            }
            if !field.isFirstResponder() {
                idle(field);
                field.becomeFirstResponder();
            }
        }
        let Some(field) = field.as_deref().filter(|field| field.isFirstResponder()) else {
            return;
        };
        let contents = field.text().to_string();
        let reading = read(&contents, field.markedTextRange().is_some());
        // Deletions act on the field, so an ended composition is reported first.
        if *composing || !reading.preedit.is_empty() {
            *composing = !reading.preedit.is_empty();
            ordered.write(WindowEvent::Ime(Ime::Preedit {
                window,
                value: reading.preedit,
                cursor: None,
            }));
        }
        for event in reading.typed {
            match event {
                Typed::Text(value) => {
                    ordered.write(WindowEvent::Ime(Ime::Commit { window, value }));
                }
                Typed::Return => {
                    ordered.write(typed(window, "\n".to_owned()).into());
                }
                Typed::Backspace => {
                    for state in [ButtonState::Pressed, ButtonState::Released] {
                        ordered.write(
                            KeyboardInput {
                                key_code: KeyCode::Backspace,
                                logical_key: Key::Backspace,
                                state,
                                text: None,
                                repeat: false,
                                window,
                            }
                            .into(),
                        );
                    }
                }
            }
        }
        if reading.reset {
            idle(field);
        } else if !*composing {
            keep_caret(field);
        }
    });
}

/// Empties the view for the next input.
fn idle(field: &UITextView) {
    field.setText(Some(&NSString::from_str(IDLE)));
    keep_caret(field);
}

/// Holds the caret after the invisible character, where a deletion can remove it.
#[allow(
    deprecated,
    reason = "the single range exists on every supported iOS version"
)]
fn keep_caret(field: &UITextView) {
    let end = NSRange::new(IDLE.encode_utf16().count(), 0);
    if field.selectedRange() != end {
        field.setSelectedRange(end);
    }
}

/// An invisible view that leaves typed text exactly as the keyboard produced it.
fn text_view(mtm: MainThreadMarker) -> Retained<UITextView> {
    let frame = CGRect::new(CGPoint::new(-8.0, -8.0), CGSize::new(1.0, 1.0));
    let field = UITextView::initWithFrame_textContainer(mtm.alloc(), frame, None);
    field.setAlpha(0.0);
    field.setAutocorrectionType(UITextAutocorrectionType::No);
    field.setAutocapitalizationType(UITextAutocapitalizationType::None);
    field.setSpellCheckingType(UITextSpellCheckingType::No);
    field.setSmartQuotesType(UITextSmartQuotesType::No);
    field.setSmartDashesType(UITextSmartDashesType::No);
    field.setSmartInsertDeleteType(UITextSmartInsertDeleteType::No);
    idle(&field);
    field
}
