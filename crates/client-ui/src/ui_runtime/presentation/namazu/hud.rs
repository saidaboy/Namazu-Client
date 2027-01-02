//! The movable HUD elements: armor, totems, readouts, effects, the inventory and the touch zoom
//! button, and the attack gauge under the crosshair.

use super::super::publish::namazu::{EffectLine, NamazuCapture, PreviewStack, WornItem};
use super::{
    NamazuState,
    config::{ArmorConfig, ArmorSlots, DurabilityDisplay, Element},
    labels::Labels,
    paint::{ACCENT, BORDER, FILL, Painter, TEXT, TEXT_HEIGHT, WHITE, durability_color},
};
use assets::HudTextureRole;

/// The hotbar's cell pitch and depth, which the armor widget shares.
const SLOT: f32 = 20.0;
const DEPTH: f32 = 22.0;
/// Remaining durability at or below which a piece is about to break, in points and as a share.
const WARNING_POINTS: u32 = 20;
const WARNING_SHARE: f32 = 0.05;

/// One row of the effect list: its height, the gap under it, and its icon's size.
const EFFECT_ROW: f32 = 23.0;
const EFFECT_GAP: f32 = 1.0;
const EFFECT_ICON: f32 = 18.0;
/// The inventory's cells and the rim around them.
const CARRIED_CELL: f32 = 18.0;
const CARRIED_COLUMNS: usize = 9;
const CARRIED_RIM: f32 = 2.0;
const CARRIED_SIZE: [f32; 2] = [
    CARRIED_CELL * CARRIED_COLUMNS as f32 + CARRIED_RIM * 2.0,
    CARRIED_CELL * 3.0 + CARRIED_RIM * 2.0,
];
/// The see-through black behind the readouts, effects and inventory.
const BACKDROP: [u8; 4] = [0, 0, 0, 0x60];

const HOTBAR: [HudTextureRole; 4] = [
    HudTextureRole::Hotbar0,
    HudTextureRole::Hotbar1,
    HudTextureRole::Hotbar2,
    HudTextureRole::Hotbar3,
];

/// Outlines drawn in empty slots: helmet, chestplate, leggings and boots, one bit per pixel.
const EMPTY_ICONS: [[u16; 16]; 4] = [
    [
        0, 0, 0, 0x07e0, 0x0810, 0x1008, 0x1008, 0x1008, 0x13c8, 0x1428, 0x1428, 0x1c38, 0, 0, 0, 0,
    ],
    [
        0, 0, 0x1e78, 0x2184, 0x4002, 0x4002, 0x6816, 0x1818, 0x0810, 0x0810, 0x0810, 0x0810,
        0x0810, 0x0ff0, 0, 0,
    ],
    [
        0, 0, 0x0ff0, 0x0810, 0x0810, 0x0990, 0x0a50, 0x0a50, 0x0a50, 0x0a50, 0x0a50, 0x0a50,
        0x0a50, 0x0e70, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0x0e70, 0x0a50, 0x0a50, 0x0a50, 0x0a50, 0x3a5c, 0x2244, 0x3e7c, 0, 0, 0,
    ],
];

/// Whether a piece is nearly broken.
pub(super) fn nearly_broken(durability: Option<[u32; 2]>) -> bool {
    durability.is_some_and(|[left, full]| {
        full > 0 && (left <= WARNING_POINTS || left as f32 / full as f32 <= WARNING_SHARE)
    })
}

/// The slots the widget draws, in drawing order, as `(armor index, worn item)`.
pub(super) fn armor_slots(
    config: &ArmorConfig,
    armor: &[Option<WornItem>; 4],
    preview: bool,
) -> Vec<(usize, Option<WornItem>)> {
    let any = armor.iter().any(Option::is_some);
    let mut slots: Vec<_> = armor
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, worn)| match config.slots {
            ArmorSlots::Worn => worn.is_some() || preview && !any,
            ArmorSlots::AllWhenWorn => any || preview,
            ArmorSlots::Always => true,
        })
        .collect();
    if config.reversed {
        slots.reverse();
    }
    slots
}

/// The durability text under a piece, when the player asked for one.
pub(super) fn durability_text(
    display: DurabilityDisplay,
    durability: Option<[u32; 2]>,
) -> Option<String> {
    let [left, full] = durability.filter(|[_, full]| *full > 0)?;
    match display {
        DurabilityDisplay::Number => Some(left.to_string()),
        DurabilityDisplay::Percent => {
            let percent = (left as f32 * 100.0 / full as f32).ceil() as u32;
            Some(format!("{percent}%"))
        }
        DurabilityDisplay::Bar | DurabilityDisplay::Off => None,
    }
}

/// Everything one element draws from.
pub(super) struct HudFacts<'a> {
    pub capture: &'a NamazuCapture,
    pub labels: &'a Labels,
    /// The editor shows every switched-on element, whether or not it has something to say.
    pub preview: bool,
    /// The warning mark's bounce.
    pub bob: bool,
}

impl HudFacts<'_> {
    /// The effects to list: the player's own, or two examples for the editor.
    fn effects(&self) -> std::borrow::Cow<'_, [EffectLine]> {
        if !self.capture.effects.is_empty() || !self.preview {
            return std::borrow::Cow::Borrowed(&self.capture.effects);
        }
        let [sight, healing] = self.labels.sample_effects;
        std::borrow::Cow::Owned(vec![
            EffectLine {
                name: sight.into(),
                time: "∞".into(),
                icon: Some(HudTextureRole::EffectIconNightVision),
            },
            EffectLine {
                name: format!("{healing} II"),
                time: "00:03".into(),
                icon: Some(HudTextureRole::EffectIconRegeneration),
            },
        ])
    }
}

/// The natural width of one effect row.
fn effect_width(line: &EffectLine, painter: &mut Painter<'_>) -> f32 {
    let name = painter.text_size(&line.name, 1.0)[0];
    let time = painter.text_size(&line.time, 1.0)[0];
    name.max(time) + EFFECT_ICON + 10.0
}

impl NamazuState {
    /// The element's natural size, or `None` when it has nothing to draw.
    fn element_size(
        &self,
        element: Element,
        facts: &HudFacts<'_>,
        painter: &mut Painter<'_>,
    ) -> Option<[f32; 2]> {
        if !self.config.shows(element) {
            return None;
        }
        match element {
            Element::Armor => {
                let slots = armor_slots(&self.config.armor, &facts.capture.armor, facts.preview);
                let long = slots.len() as f32 * SLOT + 2.0;
                (!slots.is_empty()).then_some(if self.config.armor.vertical {
                    [DEPTH, long]
                } else {
                    [long, DEPTH]
                })
            }
            Element::Fps | Element::Ping | Element::Tps | Element::Cps => {
                let text = self.readout(element);
                let [width, _] = painter.text_size(&text, 1.0);
                Some([width + 6.0, TEXT_HEIGHT + 2.0])
            }
            Element::Totem => {
                if facts.capture.totems == 0 && !facts.preview {
                    return None;
                }
                let [width, _] = painter.text_size(&facts.capture.totems.to_string(), 1.0);
                Some([19.0 + width, 16.0])
            }
            Element::ZoomButton => self.touch.then_some([28.0, 28.0]),
            Element::Inventory => {
                let carried = facts.capture.carried.as_deref();
                let carries = carried.is_some_and(|slots| slots.iter().any(Option::is_some));
                (carries || facts.preview).then_some(CARRIED_SIZE)
            }
            Element::Effects => {
                let lines = facts.effects();
                let width = lines
                    .iter()
                    .map(|line| effect_width(line, painter))
                    .fold(0.0, f32::max);
                let height = lines.len() as f32 * (EFFECT_ROW + EFFECT_GAP) - EFFECT_GAP;
                (!lines.is_empty()).then_some([width, height])
            }
        }
    }

    /// The text of a one-line readout.
    pub(super) fn readout(&self, element: Element) -> String {
        let value = |value: Option<u32>| value.map_or_else(|| "--".into(), |v| v.to_string());
        let readouts = &self.readouts;
        match element {
            Element::Fps => format!("FPS: {}", value(readouts.fps)),
            Element::Tps => readouts.tps_tenths.map_or_else(
                || "TPS: --".into(),
                |tenths| format!("TPS: {}.{}", tenths / 10, tenths % 10),
            ),
            Element::Cps => format!("CPS: {} | {}", readouts.cps[0], readouts.cps[1]),
            _ => format!("Ping: {} ms", value(readouts.ping)),
        }
    }

    /// Draws one element at its placement and returns the box it took, in GUI pixels.
    pub(super) fn draw_element(
        &self,
        element: Element,
        facts: &HudFacts<'_>,
        painter: &mut Painter<'_>,
        viewport: [f32; 2],
    ) -> Option<[f32; 4]> {
        let placement = self.config.layout.get(element);
        // Text is measured at the scale it draws, since glyph rounding depends on it.
        painter.place([0.0; 2], placement.scale);
        let size = self.element_size(element, facts, painter);
        let area = size.map(|size| {
            let area = placement.resolve(size, viewport);
            painter.place([area[0], area[1]], placement.scale);
            self.draw_placed(element, facts, painter, size);
            area
        });
        painter.place([0.0; 2], 1.0);
        area
    }

    /// Draws an element whose natural box of `size` starts at the painter's origin.
    fn draw_placed(
        &self,
        element: Element,
        facts: &HudFacts<'_>,
        painter: &mut Painter<'_>,
        size: [f32; 2],
    ) {
        match element {
            Element::Armor => self.draw_armor(facts, painter),
            Element::Fps | Element::Ping | Element::Tps | Element::Cps => {
                painter.rounded([0.0, 0.0, size[0], size[1]], 1, BACKDROP);
                let text = self.readout(element);
                painter.text([3.0, 1.0], 1.0, &text, WHITE, true);
            }
            Element::Totem => {
                if let Some(icon) = facts.capture.totem_icon {
                    painter.icon([0.0, 0.0, 16.0, 16.0], icon);
                }
                let color = if facts.capture.totems == 0 {
                    [0xff, 0x80, 0x70, 0xff]
                } else {
                    WHITE
                };
                let text = facts.capture.totems.to_string();
                painter.text([18.0, 4.0], 1.0, &text, color, true);
            }
            Element::Inventory => draw_carried(facts.capture.carried.as_deref(), painter),
            Element::Effects => {
                let side = self.config.layout.effects.pivot[0];
                for (index, line) in facts.effects().iter().enumerate() {
                    let width = effect_width(line, painter);
                    let x = (size[0] - width) * side;
                    let y = index as f32 * (EFFECT_ROW + EFFECT_GAP);
                    draw_effect(line, [x, y, width, EFFECT_ROW], painter);
                }
            }
            Element::ZoomButton => {
                let (fill, text) = if self.zooming {
                    (ACCENT, BORDER)
                } else {
                    (FILL, TEXT)
                };
                let translucent = |[r, g, b, _]: [u8; 4]| [r, g, b, 0xc8];
                painter.framed(
                    [0.0, 0.0, size[0], size[1]],
                    3,
                    1.0,
                    translucent(fill),
                    translucent(BORDER),
                );
                painter.label(
                    [2.0, 0.0, size[0] - 4.0, size[1]],
                    0.8,
                    facts.labels.zoom_button,
                    text,
                    false,
                );
            }
        }
    }

    /// Java's attack gauge under the crosshair, while an attack is charging.
    pub(super) fn draw_attack_gauge(&self, painter: &mut Painter<'_>, viewport: [f32; 2]) {
        let Some(charge) = self.attack_charge.filter(|charge| *charge < 1.0) else {
            return;
        };
        let [x, y] = [viewport[0] / 2.0 - 8.0, viewport[1] / 2.0 + 9.0];
        painter.place([0.0; 2], 1.0);
        painter.solid([x, y, 16.0, 4.0], [0, 0, 0, 0x90]);
        painter.solid([x + 1.0, y + 1.0, 14.0, 2.0], [0x60, 0x60, 0x60, 0xc0]);
        let filled = (14.0 * charge.max(0.0)).floor();
        painter.solid([x + 1.0, y + 1.0, filled, 2.0], WHITE);
    }

    /// The hotbar-styled armor widget.
    fn draw_armor(&self, facts: &HudFacts<'_>, painter: &mut Painter<'_>) {
        let config = &self.config.armor;
        let slots = armor_slots(config, &facts.capture.armor, facts.preview);
        draw_armor_back(config.vertical, slots.len(), painter);
        for (index, (piece, worn)) in slots.into_iter().enumerate() {
            let along = 3.0 + SLOT * index as f32;
            let at = if config.vertical {
                [3.0, along]
            } else {
                [along, 3.0]
            };
            let Some(worn) = worn else {
                draw_empty(painter, at, piece);
                continue;
            };
            if let Some(icon) = worn.icon {
                painter.icon([at[0], at[1], 16.0, 16.0], icon);
            }
            let share = worn
                .durability
                .filter(|[_, full]| *full > 0)
                .map(|[left, full]| left as f32 / full as f32);
            if let Some(text) = durability_text(config.durability, worn.durability) {
                let size = painter.text_size(&text, 0.6);
                painter.text(
                    [at[0] + 8.0 - size[0] / 2.0, at[1] + 11.0],
                    0.6,
                    &text,
                    durability_color(share.unwrap_or(1.0)),
                    true,
                );
            } else if config.durability == DurabilityDisplay::Bar
                && let Some(share) = share.filter(|share| *share < 1.0)
            {
                painter.durability_bar(at, share);
            }
            if config.warning && nearly_broken(worn.durability) {
                let lift = if facts.bob { 1.0 } else { 0.0 };
                painter.text(
                    [at[0] + 12.0, at[1] - 3.0 - lift],
                    1.0,
                    "!",
                    [0xff, 0x50, 0x40, 0xff],
                    true,
                );
            }
        }
    }
}

/// One effect: its name over its time left, and its icon on the right.
fn draw_effect(line: &EffectLine, area: [f32; 4], painter: &mut Painter<'_>) {
    let [x, y, width, height] = area;
    painter.rounded(area, 1, BACKDROP);
    painter.text([x + 4.0, y + 1.5], 1.0, &line.name, WHITE, true);
    painter.text(
        [x + 4.0, y + 12.0],
        1.0,
        &line.time,
        [0xd0, 0xd0, 0xd0, 0xff],
        true,
    );
    if let Some(icon) = line.icon {
        let at = [
            x + width - EFFECT_ICON - 3.0,
            y + (height - EFFECT_ICON) / 2.0,
        ];
        painter.hud_sprite([at[0], at[1], EFFECT_ICON, EFFECT_ICON], icon, 1.0);
    }
}

/// The three inventory rows above the hotbar's own.
fn draw_carried(stacks: Option<&[Option<PreviewStack>]>, painter: &mut Painter<'_>) {
    painter.rounded([0.0, 0.0, CARRIED_SIZE[0], CARRIED_SIZE[1]], 2, BACKDROP);
    for index in 0..CARRIED_COLUMNS * 3 {
        let x = CARRIED_RIM + (index % CARRIED_COLUMNS) as f32 * CARRIED_CELL;
        let y = CARRIED_RIM + (index / CARRIED_COLUMNS) as f32 * CARRIED_CELL;
        painter.solid([x + 1.0, y + 1.0, 16.0, 16.0], [0xff, 0xff, 0xff, 0x18]);
        if let Some(stack) = stacks.and_then(|stacks| stacks.get(index).copied().flatten()) {
            painter.stack([x + 1.0, y + 1.0], &stack);
        }
    }
}

/// The vanilla hotbar's own art, or its shape in plain colours before that art loads.
fn draw_armor_back(vertical: bool, count: usize, painter: &mut Painter<'_>) {
    let long = count as f32 * SLOT + 2.0;
    if painter.hud.is_none() {
        let area = if vertical {
            [0.0, 0.0, DEPTH, long]
        } else {
            [0.0, 0.0, long, DEPTH]
        };
        painter.framed(area, 1, 1.0, [0, 0, 0, 0x80], [0, 0, 0, 0xb0]);
        return;
    }
    let (start, end) = (HudTextureRole::HotbarStartCap, HudTextureRole::HotbarEndCap);
    for (index, role) in HOTBAR.into_iter().take(count).enumerate() {
        let at = SLOT * index as f32;
        if vertical {
            // Stacked cells share a rim, so all but the last stop above theirs.
            let keep = if index + 1 == count { DEPTH } else { SLOT };
            let share = keep / DEPTH;
            painter.hud_sprite([1.0, at, SLOT, keep], role, share);
            painter.hud_sprite([0.0, at, 1.0, keep], start, share);
            painter.hud_sprite([21.0, at, 1.0, keep], end, share);
        } else {
            painter.hud_sprite([1.0 + at, 0.0, SLOT, DEPTH], role, 1.0);
        }
    }
    if !vertical {
        painter.hud_sprite([0.0, 0.0, 1.0, DEPTH], start, 1.0);
        painter.hud_sprite([long - 1.0, 0.0, 1.0, DEPTH], end, 1.0);
    }
}

/// Draws an empty slot's outline as runs of pixels.
fn draw_empty(painter: &mut Painter<'_>, [x, y]: [f32; 2], piece: usize) {
    for (row, bits) in EMPTY_ICONS[piece].into_iter().enumerate() {
        let lit = |column: u32| column < 16 && bits & (0x8000 >> column) != 0;
        let mut column = 0;
        while column < 16 {
            let start = column;
            while lit(column) {
                column += 1;
            }
            if column > start {
                let width = (column - start) as f32;
                painter.solid(
                    [x + start as f32, y + row as f32, width, 1.0],
                    [0xa0, 0xa0, 0xa0, 0x90],
                );
            }
            column += 1;
        }
    }
}
