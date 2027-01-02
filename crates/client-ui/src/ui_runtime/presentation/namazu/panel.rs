//! The module list: every feature's switch and choices, opened from the middle of the editor.

use super::{
    Drag, Hit, NamazuState,
    binds::BindSlot,
    config::{ArmorSlots, DurabilityDisplay, Feature, ZOOM_RANGE, ZOOM_STEP},
    labels::Labels,
    paint::{ACCENT, BORDER, DIM_TEXT, FILL, Painter, RAISED, SUNKEN, TEXT},
};

/// The panel's natural size; it shrinks to fit a smaller screen.
const SIZE: [f32; 2] = [440.0, 190.0];
const LIST: [f32; 4] = [8.0, 26.0, 256.0, 133.0];
const LIST_ROWS: usize = 7;
const ROW: f32 = 19.0;
const PANE: [f32; 4] = [270.0, 26.0, 162.0, 133.0];
const OPTION: f32 = 19.0;

/// A choice the right side changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    Direction,
    Durability,
    Slots,
    Order,
    Warning,
    ZoomFactor,
    ZoomMode,
    ZoomKey,
    ZoomPad,
}

/// The choices of one feature, in order.
fn choices(feature: Feature, touch: bool) -> &'static [Choice] {
    match feature {
        Feature::ArmorHud => &[
            Choice::Direction,
            Choice::Durability,
            Choice::Slots,
            Choice::Order,
            Choice::Warning,
        ],
        // A phone zooms with the on-screen button or a controller.
        Feature::Zoom if touch => &[Choice::ZoomFactor, Choice::ZoomMode, Choice::ZoomPad],
        Feature::Zoom => &[
            Choice::ZoomFactor,
            Choice::ZoomMode,
            Choice::ZoomKey,
            Choice::ZoomPad,
        ],
        _ => &[],
    }
}

/// The value `step` places after `current` in `all`, wrapping round.
fn cycle<T: Copy + PartialEq>(all: &[T], current: T, step: i32) -> T {
    let index = all.iter().position(|value| *value == current).unwrap_or(0) as i32;
    all[(index + step).rem_euclid(all.len() as i32) as usize]
}

/// A zoom factor on the button grid and inside its range.
pub(super) fn zoom_factor(value: f32) -> f32 {
    ((value / ZOOM_STEP).round() * ZOOM_STEP).clamp(ZOOM_RANGE[0], ZOOM_RANGE[1])
}

impl NamazuState {
    /// Moves one choice by `step` places.
    pub(super) fn step_choice(&mut self, choice: Choice, step: i32) {
        let config = &mut self.config;
        match choice {
            Choice::Direction => config.armor.vertical = !config.armor.vertical,
            Choice::Order => config.armor.reversed = !config.armor.reversed,
            Choice::Warning => config.armor.warning = !config.armor.warning,
            Choice::ZoomMode => config.zoom.toggle = !config.zoom.toggle,
            Choice::Durability => {
                config.armor.durability = cycle(
                    &[
                        DurabilityDisplay::Bar,
                        DurabilityDisplay::Number,
                        DurabilityDisplay::Percent,
                        DurabilityDisplay::Off,
                    ],
                    config.armor.durability,
                    step,
                );
            }
            Choice::Slots => {
                config.armor.slots = cycle(
                    &[
                        ArmorSlots::Worn,
                        ArmorSlots::AllWhenWorn,
                        ArmorSlots::Always,
                    ],
                    config.armor.slots,
                    step,
                );
            }
            // These take a press of the real control instead.
            Choice::ZoomKey | Choice::ZoomPad => {}
            Choice::ZoomFactor => {
                config.zoom.factor = zoom_factor(config.zoom.factor + step as f32 * ZOOM_STEP);
            }
        }
    }

    fn choice_value(&self, choice: Choice, labels: &Labels) -> String {
        let (armor, zoom) = (&self.config.armor, &self.config.zoom);
        match choice {
            Choice::Direction => labels.directions[usize::from(armor.vertical)].into(),
            Choice::Durability => labels.durability_name(armor.durability).into(),
            Choice::Slots => labels.slots_name(armor.slots).into(),
            Choice::Order => labels.orders[usize::from(armor.reversed)].into(),
            Choice::Warning => labels.switch(armor.warning).into(),
            Choice::ZoomFactor => format!("x{:.1}", zoom.factor),
            Choice::ZoomMode => labels.modes[usize::from(zoom.toggle)].into(),
            Choice::ZoomKey => zoom
                .key
                .map_or_else(|| labels.unbound.into(), |bind| bind.label()),
            Choice::ZoomPad => zoom
                .pad
                .map_or_else(|| labels.unbound.into(), |bind| bind.label()),
        }
    }

    /// Draws the panel in the middle of the screen and records what a press on it does.
    pub(super) fn draw_panel(
        &mut self,
        labels: &Labels,
        painter: &mut Painter<'_>,
        viewport: [f32; 2],
    ) {
        let fit = ((viewport[0] - 8.0) / SIZE[0])
            .min((viewport[1] - 8.0) / SIZE[1])
            .clamp(0.25, 1.0);
        painter.place([0.0; 2], 1.0);
        painter.solid([0.0, 0.0, viewport[0], viewport[1]], [0, 0, 0, 0x60]);
        painter.place(
            [
                (viewport[0] - SIZE[0] * fit) / 2.0,
                (viewport[1] - SIZE[1] * fit) / 2.0,
            ],
            fit,
        );
        painter.framed([0.0, 0.0, SIZE[0], SIZE[1]], 4, 2.0, FILL, BORDER);
        painter.text([12.0, 9.0], 1.0, "Namazu Client", TEXT, true);
        painter.text([104.0, 10.0], 0.9, labels.modules, DIM_TEXT, false);
        self.button([SIZE[0] - 24.0, 6.0, 16.0, 16.0], "X", Hit::Close, painter);
        self.draw_list(labels, painter);
        self.draw_pane(labels, painter);
        let y = SIZE[1] - 27.0;
        self.button(
            [8.0, y, 150.0, 19.0],
            labels.edit_hud,
            Hit::OpenEditor,
            painter,
        );
        self.button(
            [162.0, y, 150.0, 19.0],
            labels.reset_all,
            Hit::ResetAll,
            painter,
        );
        self.button([316.0, y, 116.0, 19.0], labels.close, Hit::Close, painter);
        painter.place([0.0; 2], 1.0);
    }

    /// A raised button with a centred label.
    pub(super) fn button(
        &mut self,
        area: [f32; 4],
        label: &str,
        hit: Hit,
        painter: &mut Painter<'_>,
    ) {
        painter.framed(area, 2, 1.0, RAISED, BORDER);
        painter.label(
            [area[0] + 3.0, area[1], area[2] - 6.0, area[3]],
            0.9,
            label,
            TEXT,
            false,
        );
        self.hits.push((painter.placed(area), hit));
    }

    /// Every feature with its switch.
    fn draw_list(&mut self, labels: &Labels, painter: &mut Painter<'_>) {
        painter.framed(LIST, 2, 1.0, SUNKEN, BORDER);
        for (index, feature) in Feature::ALL.into_iter().enumerate() {
            let width = LIST[2] / 2.0;
            let area = [
                LIST[0] + (index / LIST_ROWS) as f32 * width,
                LIST[1] + (index % LIST_ROWS) as f32 * ROW,
                width,
                ROW,
            ];
            if self.feature == feature {
                painter.rounded(
                    [area[0] + 1.0, area[1] + 1.0, area[2] - 2.0, area[3] - 2.0],
                    2,
                    RAISED,
                );
            }
            painter.line(
                [area[0] + 7.0, area[1], area[2] - 41.0, area[3]],
                0.95,
                labels.feature(feature),
                TEXT,
            );
            self.hits.push((painter.placed(area), Hit::Select(feature)));
            let on = self.config.enabled(feature);
            let switch = [area[0] + area[2] - 30.0, area[1] + 4.0, 24.0, 11.0];
            painter.framed(switch, 2, 1.0, if on { ACCENT } else { BORDER }, BORDER);
            let knob = if on {
                switch[0] + 13.0
            } else {
                switch[0] + 1.0
            };
            painter.rounded([knob, switch[1] + 1.0, 10.0, 9.0], 1, TEXT);
            // The whole end of the row switches, so a finger need not hit the drawing.
            let end = [switch[0] - 5.0, area[1], 35.0, ROW];
            self.hits.push((painter.placed(end), Hit::Toggle(feature)));
        }
    }

    /// What the chosen feature does, and its choices.
    fn draw_pane(&mut self, labels: &Labels, painter: &mut Painter<'_>) {
        painter.framed(PANE, 2, 1.0, SUNKEN, BORDER);
        let (x, width) = (PANE[0] + 7.0, PANE[2] - 14.0);
        let mut y = PANE[1] + 5.0;
        for line in labels.description(self.feature) {
            if !line.is_empty() {
                painter.line([x, y, width, 10.0], 0.8, line, DIM_TEXT);
                y += 10.0;
            }
        }
        y += 3.0;
        for choice in choices(self.feature, self.touch) {
            let name = match choice {
                Choice::Direction => labels.direction,
                Choice::Durability => labels.durability,
                Choice::Slots => labels.slots,
                Choice::Order => labels.order,
                Choice::Warning => labels.warning,
                Choice::ZoomFactor => labels.factor,
                Choice::ZoomMode => labels.mode,
                Choice::ZoomKey => labels.key,
                Choice::ZoomPad => labels.pad,
            };
            painter.line([x, y, 48.0, OPTION - 2.0], 0.8, name, TEXT);
            let value = self.choice_value(*choice, labels);
            let slot = match choice {
                Choice::ZoomKey => Some((BindSlot::Key, labels.press_key)),
                Choice::ZoomPad => Some((BindSlot::Pad, labels.press_pad)),
                _ => None,
            };
            if let Some((slot, prompt)) = slot {
                let waiting = self.capturing == Some(slot);
                let text = if waiting { prompt } else { &value };
                let clear = 15.0;
                self.button(
                    [x + 50.0, y, width - 50.0 - clear - 2.0, clear],
                    text,
                    Hit::Capture(slot),
                    painter,
                );
                self.button(
                    [x + width - clear, y, clear, clear],
                    "X",
                    Hit::ClearBind(slot),
                    painter,
                );
                y += OPTION;
                continue;
            }
            let (start, side) = (x + 50.0, 15.0);
            let (less, more) = if *choice == Choice::ZoomFactor {
                ("-", "+")
            } else {
                ("<", ">")
            };
            self.button(
                [start, y, side, side],
                less,
                Hit::Step(*choice, -1),
                painter,
            );
            painter.label(
                [start + side + 2.0, y, width - 50.0 - side * 2.0 - 4.0, side],
                0.85,
                &value,
                ACCENT,
                false,
            );
            self.button(
                [x + width - side, y, side, side],
                more,
                Hit::Step(*choice, 1),
                painter,
            );
            y += OPTION;
            if *choice == Choice::ZoomFactor {
                self.draw_slider([x, y, width, 13.0], painter);
                y += 17.0;
            }
        }
    }

    /// The zoom slider under its buttons.
    fn draw_slider(&mut self, area: [f32; 4], painter: &mut Painter<'_>) {
        let [x, y, width, height] = area;
        let share = (self.config.zoom.factor - ZOOM_RANGE[0]) / (ZOOM_RANGE[1] - ZOOM_RANGE[0]);
        let middle = y + height / 2.0;
        painter.rounded([x, middle - 2.0, width, 4.0], 1, BORDER);
        painter.rounded([x, middle - 2.0, (width * share).max(4.0), 4.0], 1, ACCENT);
        painter.framed(
            [x + (width - 8.0) * share, y, 8.0, height],
            2,
            1.0,
            TEXT,
            BORDER,
        );
        self.hits.push((painter.placed(area), Hit::ZoomSlider));
    }

    /// Follows the pointer along the slider at `area`.
    pub(super) fn slide(&mut self, area: [f32; 4], point: [f32; 2]) {
        let share = ((point[0] - area[0]) / area[2].max(1.0)).clamp(0.0, 1.0);
        self.config.zoom.factor =
            zoom_factor(ZOOM_RANGE[0] + (ZOOM_RANGE[1] - ZOOM_RANGE[0]) * share);
        self.drag = Some(Drag::Slider(area));
    }
}
