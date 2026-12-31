//! The whole contents of a shulker box, drawn beside its tooltip in the box's colour.

use super::super::publish::namazu::{SHULKER_SLOTS, ShulkerPreview};
use super::paint::{Painter, WHITE};

const COLUMNS: usize = 9;
const CELL: f32 = 18.0;
const MARGIN: f32 = 7.0;
/// The window's size: nine by three cells inside its rim.
pub(super) const SIZE: [f32; 2] = [
    COLUMNS as f32 * CELL + MARGIN * 2.0,
    (SHULKER_SLOTS / COLUMNS) as f32 * CELL + MARGIN * 2.0,
];

/// The dye a box is painted with.
pub(super) fn tint(color: &str) -> [u8; 3] {
    match color {
        "white" => [0xf9, 0xff, 0xfe],
        "orange" => [0xf9, 0x80, 0x1d],
        "magenta" => [0xc7, 0x4e, 0xbd],
        "light_blue" => [0x3a, 0xb3, 0xda],
        "yellow" => [0xfe, 0xd8, 0x3d],
        "lime" => [0x80, 0xc7, 0x1f],
        "pink" => [0xf3, 0x8b, 0xaa],
        "gray" => [0x67, 0x72, 0x76],
        "silver" => [0x9d, 0x9d, 0x97],
        "cyan" => [0x16, 0x9c, 0x9c],
        "purple" => [0x89, 0x32, 0xb8],
        "blue" => [0x4c, 0x54, 0xc0],
        "brown" => [0x83, 0x54, 0x32],
        "green" => [0x5e, 0x7c, 0x16],
        "red" => [0xb0, 0x2e, 0x26],
        "black" => [0x48, 0x48, 0x50],
        // The undyed box's own purple.
        _ => [0x97, 0x67, 0x97],
    }
}

/// `tint` mixed toward black or white; `light` runs from -1 to 1.
fn shade(tint: [u8; 3], light: f32) -> [u8; 4] {
    let toward = if light < 0.0 { 0.0 } else { 255.0 };
    let [r, g, b] = tint.map(|channel| {
        let channel = f32::from(channel);
        (channel + (toward - channel) * light.abs()).round() as u8
    });
    [r, g, b, 0xff]
}

/// The window's top left: under the tooltip, above it when the screen ends, else by the pointer.
pub(super) fn position(
    tooltip: Option<[f32; 4]>,
    pointer: Option<[f32; 2]>,
    viewport: [f32; 2],
) -> [f32; 2] {
    let [width, height] = SIZE;
    let wanted = match (tooltip, pointer) {
        (Some([x, y, _, tall]), _) => {
            let below = y + tall + 2.0;
            let above = y - height - 2.0;
            let fits_below = below + height <= viewport[1];
            [
                x,
                if fits_below || above < 0.0 {
                    below
                } else {
                    above
                },
            ]
        }
        // Above a finger or carried box, which would cover it.
        (None, Some([x, y])) => [x - width / 2.0, y - height - 14.0],
        (None, None) => [(viewport[0] - width) / 2.0, 4.0],
    };
    [
        wanted[0].min(viewport[0] - width).max(0.0),
        wanted[1].min(viewport[1] - height).max(0.0),
    ]
}

/// Draws the window with its top left at `at`, in GUI pixels.
pub(super) fn draw(painter: &mut Painter<'_>, preview: &ShulkerPreview, at: [f32; 2]) {
    let tint = tint(preview.color);
    painter.place(at, 1.0);
    let [width, height] = SIZE;
    let (face, light, dark) = (shade(tint, 0.0), shade(tint, 0.45), shade(tint, -0.4));
    painter.framed([0.0, 0.0, width, height], 3, 1.0, face, [0, 0, 0, 0xff]);
    // Vanilla container rims are lit from the top left.
    painter.solid([3.0, 1.0, width - 6.0, 2.0], light);
    painter.solid([1.0, 3.0, 2.0, height - 6.0], light);
    painter.solid([3.0, height - 3.0, width - 6.0, 2.0], dark);
    painter.solid([width - 3.0, 3.0, 2.0, height - 6.0], dark);
    for (index, stack) in preview.slots.iter().enumerate() {
        let x = MARGIN + (index % COLUMNS) as f32 * CELL;
        let y = MARGIN + (index / COLUMNS) as f32 * CELL;
        painter.solid([x, y, CELL, CELL], shade(tint, 0.5));
        painter.solid([x, y, CELL - 1.0, CELL - 1.0], shade(tint, -0.6));
        painter.solid([x + 1.0, y + 1.0, 16.0, 16.0], shade(tint, -0.25));
        let Some(stack) = stack else {
            continue;
        };
        let at = [x + 1.0, y + 1.0];
        let cell = [at[0], at[1], 16.0, 16.0];
        match stack.icon {
            Some(icon) => painter.icon(cell, icon),
            None => painter.label(cell, 1.0, "?", WHITE, true),
        }
        if let Some([left, full]) = stack.durability
            && left < full
        {
            painter.durability_bar(at, left as f32 / full as f32);
        }
        painter.count(at, stack.count);
    }
    painter.place([0.0; 2], 1.0);
}
