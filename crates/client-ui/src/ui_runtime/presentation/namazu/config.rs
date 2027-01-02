//! Player choices for the Namazu features, saved as one JSON file.

use serde::{Deserialize, Serialize};

use super::binds::{KeyBind, PadBind};

/// Inclusive zoom multipliers a player may choose, and one button step.
pub const ZOOM_RANGE: [f32; 2] = [1.5, 20.0];
pub const ZOOM_STEP: f32 = 0.5;
/// Inclusive size multipliers of a moved HUD element.
pub const SCALE_RANGE: [f32; 2] = [0.5, 4.0];

/// The switchable features, in settings order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feature {
    ArmorHud,
    ShulkerPreview,
    Zoom,
    Fps,
    Ping,
    Nametag,
    TotemCounter,
    Fullbright,
    Tps,
    Cps,
    Inventory,
    Effects,
    JavaCombat,
}

impl Feature {
    pub const COUNT: usize = 13;
    pub const ALL: [Self; Self::COUNT] = [
        Self::ArmorHud,
        Self::ShulkerPreview,
        Self::Zoom,
        Self::Fps,
        Self::Ping,
        Self::Nametag,
        Self::TotemCounter,
        Self::Fullbright,
        Self::Tps,
        Self::Cps,
        Self::Inventory,
        Self::Effects,
        Self::JavaCombat,
    ];
}

/// A HUD surface the player may move and resize.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Armor,
    Fps,
    Ping,
    Totem,
    ZoomButton,
    Tps,
    Cps,
    Inventory,
    Effects,
}

impl Element {
    pub const COUNT: usize = 9;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Armor,
        Self::Fps,
        Self::Ping,
        Self::Totem,
        Self::ZoomButton,
        Self::Tps,
        Self::Cps,
        Self::Inventory,
        Self::Effects,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }
}

/// How the armor HUD states each piece's durability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DurabilityDisplay {
    #[default]
    Bar,
    Number,
    Percent,
    Off,
}

/// Which armor slots draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArmorSlots {
    /// Only slots wearing something.
    #[default]
    Worn,
    /// All four while any is worn.
    AllWhenWorn,
    Always,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArmorConfig {
    pub enabled: bool,
    pub vertical: bool,
    pub reversed: bool,
    pub durability: DurabilityDisplay,
    pub slots: ArmorSlots,
    pub warning: bool,
}

impl Default for ArmorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            vertical: false,
            reversed: false,
            durability: DurabilityDisplay::Bar,
            slots: ArmorSlots::Worn,
            warning: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoomConfig {
    pub enabled: bool,
    pub factor: f32,
    /// A press switches zoom on or off instead of zooming while held.
    pub toggle: bool,
    /// The key or mouse button that zooms.
    pub key: Option<KeyBind>,
    /// The controller button that zooms.
    pub pad: Option<PadBind>,
}

impl Default for ZoomConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            factor: 4.0,
            toggle: false,
            key: Some(KeyBind::C),
            pad: None,
        }
    }
}

/// Where an element sits: `pivot` of its box lands on `anchor` of the HUD, moved by `offset`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub anchor: [f32; 2],
    pub pivot: [f32; 2],
    pub offset: [f32; 2],
    pub scale: f32,
}

impl Placement {
    const fn new(anchor: [f32; 2], pivot: [f32; 2], offset: [f32; 2]) -> Self {
        Self {
            anchor,
            pivot,
            offset,
            scale: 1.0,
        }
    }

    /// `[x, y, width, height]` of a box of natural `size`, kept inside `viewport`.
    pub fn resolve(&self, size: [f32; 2], viewport: [f32; 2]) -> [f32; 4] {
        let size = size.map(|extent| extent * self.scale);
        let at = |axis: usize| {
            let wanted = viewport[axis] * self.anchor[axis] + self.offset[axis]
                - self.pivot[axis] * size[axis];
            wanted.min(viewport[axis] - size[axis]).max(0.0)
        };
        [at(0), at(1), size[0], size[1]]
    }

    /// The placement that keeps `rect` where it is, holding on to the nearest edge or centre so
    /// it stays sensible on another screen size.
    pub fn at(rect: [f32; 4], viewport: [f32; 2], scale: f32) -> Self {
        let mut placement = Self::new([0.0; 2], [0.0; 2], [0.0; 2]);
        placement.scale = scale;
        for axis in 0..2 {
            let (start, extent) = (rect[axis], rect[axis + 2]);
            let middle = (start + extent / 2.0) / viewport[axis].max(1.0);
            let hold = if middle < 1.0 / 3.0 {
                0.0
            } else if middle > 2.0 / 3.0 {
                1.0
            } else {
                0.5
            };
            placement.anchor[axis] = hold;
            placement.pivot[axis] = hold;
            placement.offset[axis] = start + hold * extent - hold * viewport[axis];
        }
        placement
    }

    fn sanitized(self, fallback: Self) -> Self {
        let finite = self
            .anchor
            .iter()
            .chain(&self.pivot)
            .chain(&self.offset)
            .all(|value| value.is_finite() && value.abs() <= 8_192.0);
        if !finite || !self.scale.is_finite() {
            return fallback;
        }
        Self {
            anchor: self.anchor.map(|value| value.clamp(0.0, 1.0)),
            pivot: self.pivot.map(|value| value.clamp(0.0, 1.0)),
            offset: self.offset,
            scale: self.scale.clamp(SCALE_RANGE[0], SCALE_RANGE[1]),
        }
    }
}

/// Every element's placement.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub armor: Placement,
    pub fps: Placement,
    pub ping: Placement,
    pub totem: Placement,
    pub zoom_button: Placement,
    pub tps: Placement,
    pub cps: Placement,
    pub inventory: Placement,
    pub effects: Placement,
}

impl Default for Layout {
    fn default() -> Self {
        Self::for_device(launcher::TOUCH_PRIMARY)
    }
}

impl Layout {
    /// A phone's movement pad and jump button fill the lower corners, so its defaults stay high.
    pub const fn for_device(touch: bool) -> Self {
        let top_left = [0.0, 0.0];
        Self {
            armor: if touch {
                Placement::new(top_left, top_left, [4.0, 34.0])
            } else {
                // Beside the hotbar, clear of the offhand slot.
                Placement::new([0.5, 1.0], [1.0, 1.0], [-124.0, -1.0])
            },
            fps: Placement::new(top_left, top_left, [4.0, 4.0]),
            ping: Placement::new(top_left, top_left, [4.0, 18.0]),
            totem: if touch {
                Placement::new(top_left, top_left, [4.0, 58.0])
            } else {
                Placement::new([0.5, 1.0], [0.0, 1.0], [96.0, -2.0])
            },
            zoom_button: Placement::new([1.0, 0.5], [1.0, 0.5], [-6.0, -30.0]),
            tps: if touch {
                Placement::new(top_left, top_left, [86.0, 4.0])
            } else {
                Placement::new(top_left, top_left, [4.0, 32.0])
            },
            cps: if touch {
                Placement::new(top_left, top_left, [86.0, 18.0])
            } else {
                Placement::new(top_left, top_left, [4.0, 46.0])
            },
            inventory: if touch {
                Placement::new(top_left, top_left, [4.0, 80.0])
            } else {
                // Above the totem count and the hunger bar.
                Placement::new([1.0, 1.0], [1.0, 1.0], [-4.0, -46.0])
            },
            effects: Placement::new([1.0, 0.0], [1.0, 0.0], [-3.0, 3.0]),
        }
    }

    pub fn get(&self, element: Element) -> &Placement {
        match element {
            Element::Armor => &self.armor,
            Element::Fps => &self.fps,
            Element::Ping => &self.ping,
            Element::Totem => &self.totem,
            Element::ZoomButton => &self.zoom_button,
            Element::Tps => &self.tps,
            Element::Cps => &self.cps,
            Element::Inventory => &self.inventory,
            Element::Effects => &self.effects,
        }
    }

    pub fn get_mut(&mut self, element: Element) -> &mut Placement {
        match element {
            Element::Armor => &mut self.armor,
            Element::Fps => &mut self.fps,
            Element::Ping => &mut self.ping,
            Element::Totem => &mut self.totem,
            Element::ZoomButton => &mut self.zoom_button,
            Element::Tps => &mut self.tps,
            Element::Cps => &mut self.cps,
            Element::Inventory => &mut self.inventory,
            Element::Effects => &mut self.effects,
        }
    }
}

/// Everything the player chose.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NamazuConfig {
    pub armor: ArmorConfig,
    pub shulker_preview: bool,
    pub zoom: ZoomConfig,
    pub fps: bool,
    pub ping: bool,
    pub own_nametag: bool,
    pub totem_counter: bool,
    pub fullbright: bool,
    pub tps: bool,
    pub cps: bool,
    pub inventory: bool,
    pub effects: bool,
    pub java_combat: bool,
    pub layout: Layout,
}

impl Default for NamazuConfig {
    fn default() -> Self {
        Self {
            armor: ArmorConfig::default(),
            shulker_preview: true,
            zoom: ZoomConfig::default(),
            fps: true,
            ping: true,
            own_nametag: true,
            totem_counter: true,
            fullbright: false,
            tps: true,
            cps: true,
            // It would cover a phone's movement pad.
            inventory: !launcher::TOUCH_PRIMARY,
            effects: true,
            java_combat: false,
            layout: Layout::default(),
        }
    }
}

impl NamazuConfig {
    /// Reads a saved file; unreadable text means defaults, and odd numbers are brought in range.
    pub fn from_json(text: &str) -> Option<Self> {
        let mut config: Self = serde_json::from_str(text).ok()?;
        let defaults = Layout::default();
        for element in Element::ALL {
            let placement = config.layout.get_mut(element);
            *placement = placement.sanitized(*defaults.get(element));
        }
        config.zoom.factor = if config.zoom.factor.is_finite() {
            config.zoom.factor.clamp(ZOOM_RANGE[0], ZOOM_RANGE[1])
        } else {
            ZoomConfig::default().factor
        };
        Some(config)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub const fn enabled(&self, feature: Feature) -> bool {
        match feature {
            Feature::ArmorHud => self.armor.enabled,
            Feature::ShulkerPreview => self.shulker_preview,
            Feature::Zoom => self.zoom.enabled,
            Feature::Fps => self.fps,
            Feature::Ping => self.ping,
            Feature::Nametag => self.own_nametag,
            Feature::TotemCounter => self.totem_counter,
            Feature::Fullbright => self.fullbright,
            Feature::Tps => self.tps,
            Feature::Cps => self.cps,
            Feature::Inventory => self.inventory,
            Feature::Effects => self.effects,
            Feature::JavaCombat => self.java_combat,
        }
    }

    pub fn toggle(&mut self, feature: Feature) {
        let value = match feature {
            Feature::ArmorHud => &mut self.armor.enabled,
            Feature::ShulkerPreview => &mut self.shulker_preview,
            Feature::Zoom => &mut self.zoom.enabled,
            Feature::Fps => &mut self.fps,
            Feature::Ping => &mut self.ping,
            Feature::Nametag => &mut self.own_nametag,
            Feature::TotemCounter => &mut self.totem_counter,
            Feature::Fullbright => &mut self.fullbright,
            Feature::Tps => &mut self.tps,
            Feature::Cps => &mut self.cps,
            Feature::Inventory => &mut self.inventory,
            Feature::Effects => &mut self.effects,
            Feature::JavaCombat => &mut self.java_combat,
        };
        *value = !*value;
    }

    /// Whether `element` belongs to a feature that is switched on.
    pub const fn shows(&self, element: Element) -> bool {
        self.enabled(match element {
            Element::Armor => Feature::ArmorHud,
            Element::Fps => Feature::Fps,
            Element::Ping => Feature::Ping,
            Element::Totem => Feature::TotemCounter,
            Element::ZoomButton => Feature::Zoom,
            Element::Tps => Feature::Tps,
            Element::Cps => Feature::Cps,
            Element::Inventory => Feature::Inventory,
            Element::Effects => Feature::Effects,
        })
    }
}
