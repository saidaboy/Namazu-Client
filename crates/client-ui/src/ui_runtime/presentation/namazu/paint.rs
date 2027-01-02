//! Small painting helpers in GUI pixels, on the physical pixel grid.

use super::super::{HudTexturePages, publish::namazu::PreviewStack, rect};
use assets::{HudTextureRole, RuntimeFontCatalog};
use ui::{IconRef, TextLayoutCache, TextShadow, UiNode, UiNodeId, UiVisual};
use ui_engine::text_metrics::TextMetrics;

/// The panel fill and border, sampled from the player's reference picture.
pub const FILL: [u8; 4] = [0x5d, 0x57, 0x49, 0xff];
pub const BORDER: [u8; 4] = [0x48, 0x44, 0x39, 0xff];
/// Shades of the same colour for raised, sunken and active parts.
pub const RAISED: [u8; 4] = [0x72, 0x6b, 0x5b, 0xff];
pub const SUNKEN: [u8; 4] = [0x4f, 0x4a, 0x3e, 0xff];
pub const ACCENT: [u8; 4] = [0xd9, 0xc8, 0x9a, 0xff];
pub const TEXT: [u8; 4] = [0xff, 0xfb, 0xf0, 0xff];
pub const DIM_TEXT: [u8; 4] = [0xc9, 0xc2, 0xb1, 0xff];
pub const WHITE: [u8; 4] = [0xff; 4];

/// A label's natural height at scale 1, in GUI pixels.
pub const TEXT_HEIGHT: f32 = 10.0;

/// The frame's fonts and pages, borrowed for one surface.
pub(in crate::ui_runtime::presentation) struct Painter<'a> {
    pub nodes: &'a mut Vec<UiNode>,
    pub next: &'a mut u32,
    pub solid_page: u16,
    pub layouts: &'a mut TextLayoutCache,
    pub font: &'a RuntimeFontCatalog,
    pub metrics: TextMetrics,
    pub hud: Option<&'a HudTexturePages>,
    /// Where local coordinates start, and how much larger than GUI pixels they draw.
    pub origin: [f32; 2],
    pub zoom: f32,
}

impl Painter<'_> {
    /// Moves local coordinates to `origin` at `zoom`, both in GUI pixels.
    pub fn place(&mut self, origin: [f32; 2], zoom: f32) {
        self.origin = origin;
        self.zoom = zoom;
    }

    /// A local coordinate in logical pixels, on a physical pixel edge.
    fn edge(&self, axis: usize, value: f32) -> f32 {
        let physical = (self.origin[axis] + value * self.zoom) * self.metrics.gui_scale;
        physical.round() / self.metrics.dpi_scale.get()
    }

    fn push(&mut self, [x, y, width, height]: [f32; 4], visual: UiVisual) {
        let edges = [
            self.edge(0, x),
            self.edge(1, y),
            self.edge(0, x + width),
            self.edge(1, y + height),
        ];
        // An empty or unrepresentable box draws nothing.
        if edges[2] <= edges[0] || edges[3] <= edges[1] {
            return;
        }
        let Ok(bounds) = rect(edges[0], edges[1], edges[2], edges[3]) else {
            return;
        };
        self.nodes
            .push(UiNode::new(UiNodeId::new(*self.next), None, bounds).with_visual(visual));
        *self.next = self.next.saturating_add(1);
    }

    /// A local box in GUI pixels, where presses are compared.
    pub fn placed(&self, [x, y, width, height]: [f32; 4]) -> [f32; 4] {
        [
            self.origin[0] + x * self.zoom,
            self.origin[1] + y * self.zoom,
            width * self.zoom,
            height * self.zoom,
        ]
    }

    pub fn solid(&mut self, area: [f32; 4], color: [u8; 4]) {
        let texture_page = self.solid_page;
        self.push(
            area,
            UiVisual::Solid {
                texture_page,
                color,
            },
        );
    }

    pub fn icon(&mut self, area: [f32; 4], icon: IconRef) {
        let IconRef {
            page: texture_page,
            uv,
            glint,
            color_mask,
        } = icon;
        let visual = match (color_mask, glint) {
            (Some(tint), glint) => UiVisual::ColorMaskSprite {
                texture_page,
                uv,
                color: WHITE,
                tint,
                glint,
            },
            (None, true) => UiVisual::GlintSprite {
                texture_page,
                uv,
                color: WHITE,
            },
            (None, false) => UiVisual::Sprite {
                texture_page,
                uv,
                color: WHITE,
            },
        };
        self.push(area, visual);
    }

    /// Draws the top `keep` share of a vanilla HUD sprite; whether that art is loaded.
    pub fn hud_sprite(&mut self, area: [f32; 4], role: HudTextureRole, keep: f32) -> bool {
        let Some(pages) = self.hud else {
            return false;
        };
        let texture_page = pages.page;
        let [left, top, right, bottom] = pages.uv(role);
        let height = f32::from(bottom.saturating_sub(top));
        let bottom = top + ((height * keep).round() as u16).max(1);
        self.push(
            area,
            UiVisual::Sprite {
                texture_page,
                uv: [left, top, right, bottom],
                color: WHITE,
            },
        );
        true
    }

    /// Rows removed from the corners of a pixel-art rounded box, outermost first.
    fn insets(radius: usize) -> &'static [f32] {
        match radius {
            0 => &[],
            1 => &[1.0],
            2 => &[2.0, 1.0],
            3 => &[3.0, 2.0, 1.0],
            _ => &[4.0, 2.0, 1.0, 1.0],
        }
    }

    /// One solid rounded box.
    pub fn rounded(&mut self, [x, y, width, height]: [f32; 4], radius: usize, color: [u8; 4]) {
        let insets = Self::insets(radius);
        let rows = insets.len() as f32;
        if height < rows * 2.0 || width < 8.0 {
            self.solid([x, y, width, height], color);
            return;
        }
        for (row, inset) in insets.iter().enumerate() {
            let row = row as f32;
            let line = [x + inset, 0.0, width - inset * 2.0, 1.0];
            self.solid([line[0], y + row, line[2], 1.0], color);
            self.solid([line[0], y + height - row - 1.0, line[2], 1.0], color);
        }
        self.solid([x, y + rows, width, height - rows * 2.0], color);
    }

    /// A rounded box with a border of `thickness`.
    pub fn framed(
        &mut self,
        [x, y, width, height]: [f32; 4],
        radius: usize,
        thickness: f32,
        fill: [u8; 4],
        border: [u8; 4],
    ) {
        self.rounded([x, y, width, height], radius, border);
        self.rounded(
            [
                x + thickness,
                y + thickness,
                width - thickness * 2.0,
                height - thickness * 2.0,
            ],
            radius.saturating_sub(1),
            fill,
        );
    }

    /// Text metrics for a run drawn `scale` times the local pixel.
    fn run(&self, scale: f32) -> TextMetrics {
        let mut metrics = TextMetrics::for_gui_scale(
            self.metrics.dpi_scale,
            self.metrics.gui_scale * self.zoom * scale,
        );
        metrics.native_gui_scale = self.metrics.native_gui_scale;
        metrics
    }

    /// The local size of one line of text.
    pub fn text_size(&mut self, text: &str, scale: f32) -> [f32; 2] {
        let metrics = self.run(scale);
        let local = self.metrics.gui_scale * self.zoom / self.metrics.dpi_scale.get();
        self.layouts
            .layout(metrics.request(text, MAX_TEXT_64, self.font))
            .map_or([0.0; 2], |layout| {
                layout.size_64().map(|size| size as f32 / 64.0 / local)
            })
    }

    /// Draws one line with its top left at `at`; returns its local width.
    pub fn text(
        &mut self,
        at: [f32; 2],
        scale: f32,
        text: &str,
        color: [u8; 4],
        shadow: bool,
    ) -> f32 {
        let metrics = self.run(scale);
        let Ok(layout) = self
            .layouts
            .layout(metrics.request(text, MAX_TEXT_64, self.font))
        else {
            return 0.0;
        };
        let local = self.metrics.gui_scale * self.zoom / self.metrics.dpi_scale.get();
        let [width, height] = layout.size_64().map(|size| size as f32 / 64.0 / local);
        self.push(
            [at[0], at[1], width, height],
            UiVisual::Text {
                layout,
                color,
                shadow: if shadow {
                    metrics.shadow()
                } else {
                    TextShadow::None
                },
            },
        );
        width
    }

    /// Draws one line from the left of `area`, centred in its height and shrunk when too wide.
    pub fn line(&mut self, area: [f32; 4], scale: f32, text: &str, color: [u8; 4]) {
        let natural = self.text_size(text, scale)[0];
        let fitted = scale * (area[2] / natural.max(1.0)).min(1.0);
        let height = self.text_size(text, fitted)[1];
        let y = area[1] + (area[3] - height) / 2.0;
        self.text([area[0], y], fitted, text, color, false);
    }

    /// Draws one line centred in `area`, shrunk when it is too wide.
    pub fn label(&mut self, area: [f32; 4], scale: f32, text: &str, color: [u8; 4], shadow: bool) {
        let [x, y, width, height] = area;
        let natural = self.text_size(text, scale)[0];
        let fitted = if natural > width && natural > 0.0 {
            scale * width / natural
        } else {
            scale
        };
        let size = self.text_size(text, fitted);
        self.text(
            [x + (width - size[0]) / 2.0, y + (height - size[1]) / 2.0],
            fitted,
            text,
            color,
            shadow,
        );
    }

    /// Vanilla's item durability bar under a 16-pixel icon at `[x, y]`.
    pub fn durability_bar(&mut self, [x, y]: [f32; 2], fraction: f32) {
        self.solid([x + 2.0, y + 13.0, 13.0, 2.0], [0, 0, 0, 0xff]);
        self.solid(
            [x + 2.0, y + 13.0, (13.0 * fraction).round().max(1.0), 1.0],
            durability_color(fraction),
        );
    }

    /// A stack's icon, durability and count in a 16-pixel cell at `[x, y]`.
    pub fn stack(&mut self, at: [f32; 2], stack: &PreviewStack) {
        let cell = [at[0], at[1], 16.0, 16.0];
        match stack.icon {
            Some(icon) => self.icon(cell, icon),
            None => self.label(cell, 1.0, "?", WHITE, true),
        }
        if let Some([left, full]) = stack.durability
            && left < full
        {
            self.durability_bar(at, left as f32 / full as f32);
        }
        self.count(at, stack.count);
    }

    /// A stack count in vanilla's corner of a 16-pixel icon at `[x, y]`.
    pub fn count(&mut self, [x, y]: [f32; 2], count: u32) {
        if count > 1 {
            let text = count.to_string();
            let [width, height] = self.text_size(&text, 1.0);
            self.text(
                [x + 17.0 - width, y + 18.0 - height],
                1.0,
                &text,
                WHITE,
                true,
            );
        }
    }
}

/// Wider than any screen, so a single line never wraps.
const MAX_TEXT_64: u32 = 8_192 * 64;

/// Red when nearly broken through yellow to green when whole, as vanilla's bar.
pub fn durability_color(fraction: f32) -> [u8; 4] {
    let fraction = fraction.clamp(0.0, 1.0);
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    [
        channel(2.0 - fraction * 2.0),
        channel(fraction * 2.0),
        0,
        0xff,
    ]
}
