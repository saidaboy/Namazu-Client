//! Text an input method is still composing, such as kana waiting for conversion.
//!
//! The platform hides its own composition window, so the client draws the text: inside the chat
//! box while chat is open, and in a strip at the edited field or above the bottom edge elsewhere.

use super::{UiNode, UiPresentationRuntime, namazu::paint};
use launcher::menu::MenuField;
use ui_engine::text_metrics::TextMetrics;

/// GUI pixels between the strip's edge and its text.
const PADDING: f32 = 3.0;
/// How far above the bottom edge the strip floats when no field position is known.
const BOTTOM_GAP: f32 = 40.0;

#[derive(Default)]
pub(super) struct Composition {
    text: String,
    /// The menu field being edited, whose drawn position anchors the strip.
    field: Option<MenuField>,
    /// Window-logical point under the drawn text, where candidates belong.
    anchor: Option<[f32; 2]>,
}

impl UiPresentationRuntime {
    /// Records the text being composed; whether it changed.
    pub fn set_composition(&mut self, text: &str) -> bool {
        if self.composition.text == text {
            return false;
        }
        text.clone_into(&mut self.composition.text);
        // A retained menu frame has no strip, or an outdated one.
        self.menu.retained_menu = None;
        true
    }

    /// The text being composed, empty when there is none.
    pub fn composition(&self) -> &str {
        &self.composition.text
    }

    /// Window-logical point below the text being composed.
    pub fn composition_anchor(&self) -> Option<[f32; 2]> {
        self.composition.anchor
    }

    /// Draws the text being composed over the frame, unless the chat box already shows it.
    pub(super) fn append_composition(
        &mut self,
        nodes: &mut Vec<UiNode>,
        next: &mut u32,
        metrics: TextMetrics,
        content: [f32; 2],
        in_chat: bool,
    ) {
        let origin = [self.safe_area.left(), self.safe_area.top()];
        if in_chat {
            self.composition.anchor = self
                .chat_input_bounds()
                .map(|bounds| [bounds.min().x(), bounds.max().y()]);
            return;
        }
        self.composition.field = self.menu.menu_view.as_ref().and_then(|view| view.field);
        let at = self
            .composition
            .field
            .and_then(|field| self.menu_ime_position(field));
        let pixel = metrics.gui_scale / metrics.dpi_scale.get();
        let [width, height] = content.map(|extent| extent / pixel);
        let text = std::mem::take(&mut self.composition.text);
        let mut painter = paint::Painter {
            nodes,
            next,
            solid_page: self.images.solid_texture_page,
            layouts: &mut self.text.layouts,
            font: &self.text.font,
            metrics,
            hud: None,
            origin: [0.0; 2],
            zoom: 1.0,
        };
        let size = painter.text_size(if text.is_empty() { " " } else { &text }, 1.0);
        let boxed = [size[0] + PADDING * 2.0, size[1] + PADDING * 2.0];
        let [left, top] = at.map_or(
            [(width - boxed[0]) / 2.0, height - BOTTOM_GAP - boxed[1]],
            |at| [0, 1].map(|axis| (at[axis] - origin[axis]) / pixel),
        );
        let left = left.min(width - boxed[0]).max(0.0);
        let top = top.min(height - boxed[1]).max(0.0);
        if !text.is_empty() {
            painter.framed(
                [left, top, boxed[0], boxed[1]],
                0,
                1.0,
                paint::SUNKEN,
                paint::ACCENT,
            );
            painter.text(
                [left + PADDING, top + PADDING],
                1.0,
                &text,
                paint::TEXT,
                false,
            );
            painter.solid(
                [left + PADDING, top + boxed[1] - 2.0, size[0], 1.0],
                paint::ACCENT,
            );
        }
        self.composition.text = text;
        self.composition.anchor = Some([
            left * pixel + origin[0],
            (top + boxed[1]) * pixel + origin[1],
        ]);
    }
}
