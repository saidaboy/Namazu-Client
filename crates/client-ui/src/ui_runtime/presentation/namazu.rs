//! The Namazu features: movable HUD elements, the shulker preview, and their two screens.
//!
//! They are part of the client rather than a mod, so they also work where mods cannot run.

use super::{HudTexturePages, UiNode, UiPresentationRuntime, UiRuntime};
use launcher::menu::settings_options::SettingId;
use ui_engine::text_metrics::TextMetrics;

pub mod binds;
pub mod config;
mod editor;
mod hud;
mod labels;
pub(super) mod paint;
mod panel;
mod preview;
#[cfg(test)]
mod tests;

use binds::{BindSlot, KeyBind, PadBind};
use config::{Element, Feature, Layout, NamazuConfig};
use hud::HudFacts;
use labels::Labels;
use paint::Painter;
use panel::Choice;

/// Milliseconds between the two positions of a low-durability mark.
const BOB_MILLIS: u64 = 300;

/// The Namazu screen that owns input, when one is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NamazuScreen {
    #[default]
    None,
    /// The module list.
    Settings,
    /// The movable elements, with the button that opens the module list.
    Editor,
}

/// The numbers the one-line elements show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Readouts {
    pub fps: Option<u32>,
    pub ping: Option<u32>,
    /// The server's estimated ticks each second, times ten.
    pub tps_tenths: Option<u32>,
    /// Attack and use presses in the last second.
    pub cps: [u32; 2],
}

/// What a press on a drawn control does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Nothing,
    Close,
    OpenEditor,
    OpenModules,
    ResetAll,
    Capture(BindSlot),
    ClearBind(BindSlot),
    Select(Feature),
    Toggle(Feature),
    Step(Choice, i32),
    ZoomSlider,
    Resize(i32),
    UndoLayout,
    ResetLayout,
}

/// What a held pointer is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Slider([f32; 4]),
    Move {
        element: Element,
        area: [f32; 4],
        grab: [f32; 2],
    },
    Resize {
        element: Element,
        area: [f32; 4],
        scale: f32,
        from: [f32; 2],
    },
}

/// Settings, readouts and the open screen, kept across frames.
pub struct NamazuState {
    config: NamazuConfig,
    /// The configuration differs from the saved file.
    unsaved: bool,
    screen: NamazuScreen,
    /// The feature the settings panel describes.
    feature: Feature,
    /// The element the editor's size buttons change.
    selected: Option<Element>,
    /// The layout the editor opened with.
    original: Layout,
    drag: Option<Drag>,
    /// Pressable areas of the last drawn screen, topmost last.
    hits: Vec<([f32; 4], Hit)>,
    /// Where the last frame drew each element.
    areas: [Option<[f32; 4]>; Element::COUNT],
    viewport: [f32; 2],
    readouts: Readouts,
    /// How charged the next attack is, while Java combat is on.
    attack_charge: Option<f32>,
    /// The bind that takes the next pressed control.
    capturing: Option<BindSlot>,
    /// The device is played by touch, so the zoom button shows.
    touch: bool,
    zooming: bool,
}

impl Default for NamazuState {
    fn default() -> Self {
        let config = NamazuConfig::default();
        Self {
            config,
            unsaved: false,
            screen: NamazuScreen::None,
            feature: Feature::ArmorHud,
            selected: None,
            original: config.layout,
            drag: None,
            hits: Vec::new(),
            areas: [None; Element::COUNT],
            viewport: [0.0; 2],
            readouts: Readouts::default(),
            attack_charge: None,
            capturing: None,
            touch: launcher::TOUCH_PRIMARY,
            zooming: false,
        }
    }
}

/// Replaces `slot`; whether it differed.
fn store<T: PartialEq>(slot: &mut T, value: T) -> bool {
    let changed = *slot != value;
    *slot = value;
    changed
}

impl NamazuState {
    pub const fn config(&self) -> &NamazuConfig {
        &self.config
    }

    /// Installs a loaded configuration, which needs no save.
    pub fn load(&mut self, config: NamazuConfig) {
        self.config = config;
        self.original = config.layout;
        self.unsaved = false;
    }

    /// The configuration to save, once after each finished change.
    pub fn take_unsaved(&mut self) -> Option<NamazuConfig> {
        (self.drag.is_none() && std::mem::take(&mut self.unsaved)).then_some(self.config)
    }

    pub const fn screen(&self) -> NamazuScreen {
        self.screen
    }

    /// Updates the one-line readouts; whether a drawn one changed.
    pub fn set_readouts(&mut self, next: Readouts) -> bool {
        let last = std::mem::replace(&mut self.readouts, next);
        let config = &self.config;
        config.fps && last.fps != next.fps
            || config.ping && last.ping != next.ping
            || config.tps && last.tps_tenths != next.tps_tenths
            || config.cps && last.cps != next.cps
    }

    /// Updates the attack gauge; whether it changed.
    pub fn set_attack_charge(&mut self, charge: Option<f32>) -> bool {
        store(&mut self.attack_charge, charge)
    }

    /// The bind waiting for a press.
    pub const fn capturing(&self) -> Option<BindSlot> {
        self.capturing
    }

    /// Stops waiting for a press; whether a bind was waiting.
    pub fn cancel_capture(&mut self) -> bool {
        self.capturing.take().is_some()
    }

    /// Binds zoom to a key or mouse button.
    pub fn bind_key(&mut self, bind: KeyBind) -> bool {
        self.capturing = None;
        self.unsaved |= store(&mut self.config.zoom.key, Some(bind));
        true
    }

    /// Binds zoom to a controller button.
    pub fn bind_pad(&mut self, bind: PadBind) -> bool {
        self.capturing = None;
        self.unsaved |= store(&mut self.config.zoom.pad, Some(bind));
        true
    }

    /// Records whether the view is zoomed and whether touch plays the game.
    pub fn set_zoom_state(&mut self, zooming: bool, touch: bool) -> bool {
        store(&mut self.zooming, zooming) & self.touch | store(&mut self.touch, touch)
    }

    /// Where the last frame drew `element`, in GUI pixels of the HUD root.
    pub fn area(&self, element: Element) -> Option<[f32; 4]> {
        self.areas[element.index()]
    }

    fn show(&mut self, screen: NamazuScreen) -> bool {
        self.drag = None;
        self.hits.clear();
        self.selected = None;
        self.capturing = None;
        self.original = self.config.layout;
        store(&mut self.screen, screen)
    }

    /// Runs one pointer sample over the open screen; whether anything changed.
    ///
    /// `point` is in GUI pixels of the HUD root, and absent once the pointer leaves the window.
    fn pointer(&mut self, point: Option<[f32; 2]>, pressed: bool, held: bool) -> bool {
        let seen = |state: &Self| {
            (
                state.config,
                state.screen,
                state.feature,
                state.selected,
                state.capturing,
            )
        };
        let before = seen(self);
        let dragging = self.drag.is_some();
        if pressed && let Some(point) = point {
            self.drag = None;
            let hit = self
                .hits
                .iter()
                .rev()
                .find(|(area, _)| editor::contains(*area, point))
                .copied();
            match hit {
                Some((area, hit)) => self.press(hit, area, point),
                None if self.screen == NamazuScreen::Editor => self.grab(point),
                None => {}
            }
        } else if held {
            if let (Some(drag), Some(point)) = (self.drag, point) {
                self.follow(drag, point);
            }
        } else {
            self.drag = None;
        }
        self.unsaved |= before.0 != self.config;
        before != seen(self) || dragging != self.drag.is_some()
    }

    fn press(&mut self, hit: Hit, area: [f32; 4], point: [f32; 2]) {
        let capturing = self.capturing.take();
        match hit {
            Hit::Nothing => {}
            Hit::Close => {
                self.show(NamazuScreen::None);
            }
            Hit::OpenEditor => {
                self.show(NamazuScreen::Editor);
            }
            Hit::OpenModules => {
                self.show(NamazuScreen::Settings);
            }
            Hit::Capture(slot) => self.capturing = (capturing != Some(slot)).then_some(slot),
            Hit::ClearBind(BindSlot::Key) => self.config.zoom.key = None,
            Hit::ClearBind(BindSlot::Pad) => self.config.zoom.pad = None,
            Hit::ResetAll => self.config = NamazuConfig::default(),
            Hit::Select(feature) => self.feature = feature,
            Hit::Toggle(feature) => {
                self.feature = feature;
                self.config.toggle(feature);
            }
            Hit::Step(choice, step) => self.step_choice(choice, step),
            Hit::ZoomSlider => self.slide(area, point),
            Hit::Resize(steps) => self.resize_selected(steps),
            Hit::UndoLayout => self.config.layout = self.original,
            Hit::ResetLayout => self.config.layout = Layout::for_device(self.touch),
        }
    }
}

impl UiPresentationRuntime {
    /// Leaves only what the game itself draws, for tests of exact pixels, text or rebuilds.
    #[cfg(test)]
    pub(crate) fn hide_namazu(&mut self) {
        let config = &mut self.namazu.config;
        for feature in config::Feature::ALL {
            if config.enabled(feature) {
                config.toggle(feature);
            }
        }
    }

    pub fn namazu(&self) -> &NamazuState {
        &self.namazu
    }

    pub fn namazu_mut(&mut self) -> &mut NamazuState {
        &mut self.namazu
    }

    /// Switches the readouts a plain frame shows off, for tests of what else a frame draws.
    #[cfg(test)]
    pub(super) fn hide_namazu_readouts(&mut self) {
        self.namazu.config.fps = false;
        self.namazu.config.ping = false;
        self.namazu.config.tps = false;
        self.namazu.config.cps = false;
    }

    /// Opens or closes a Namazu screen, which owns input like a personal panel while open.
    pub fn show_namazu(&mut self, screen: NamazuScreen) -> bool {
        let changed = self.namazu.show(screen);
        self.screens
            .mod_ui
            .set_native_modal(screen != NamazuScreen::None);
        changed
    }

    /// Runs one pointer sample over the open Namazu screen; whether anything changed.
    pub fn namazu_pointer(&mut self, point: Option<[f32; 2]>, pressed: bool, held: bool) -> bool {
        let changed = self.namazu.pointer(point, pressed, held);
        self.screens
            .mod_ui
            .set_native_modal(self.namazu.screen != NamazuScreen::None);
        changed
    }

    /// Lends the state, its painter and the captured facts, which live in separate fields.
    fn with_namazu(
        &mut self,
        nodes: &mut Vec<UiNode>,
        next: &mut u32,
        metrics: TextMetrics,
        content: [f32; 2],
        draw: impl FnOnce(&mut NamazuState, &HudFacts<'_>, &mut Painter<'_>, [f32; 2]),
    ) {
        let pixel = metrics.gui_scale / metrics.dpi_scale.get();
        let viewport = content.map(|extent| extent / pixel);
        let capture = &self.hud.hud_frame.namazu;
        let state = &mut self.namazu;
        let armor = &state.config.armor;
        let warns = armor.enabled
            && armor.warning
            && capture
                .armor
                .iter()
                .flatten()
                .any(|worn| hud::nearly_broken(worn.durability));
        let facts = HudFacts {
            capture,
            labels: Labels::for_font(|character| self.text.font.draws(character)),
            preview: state.screen == NamazuScreen::Editor,
            bob: warns && self.time.clock.steps_since(0, BOB_MILLIS) % 2 == 1,
        };
        let pages: Option<&HudTexturePages> = self.hud.hud_textures.as_ref();
        let mut painter = Painter {
            nodes,
            next,
            solid_page: self.images.solid_texture_page,
            layouts: &mut self.text.layouts,
            font: &self.text.font,
            metrics,
            hud: pages,
            origin: [0.0; 2],
            zoom: 1.0,
        };
        state.viewport = viewport;
        draw(state, &facts, &mut painter, viewport);
    }

    /// Draws the switched-on HUD elements at the player's own positions.
    pub(super) fn append_namazu_hud(
        &mut self,
        nodes: &mut Vec<UiNode>,
        next: &mut u32,
        metrics: TextMetrics,
        content: [f32; 2],
    ) {
        let hidden = self.gameplay_settings().value(SettingId::HideHud) != 0
            || self.hud.hud_frame.death_screen;
        self.with_namazu(
            nodes,
            next,
            metrics,
            content,
            |state, facts, painter, viewport| {
                let mut areas = [None; Element::COUNT];
                if !hidden || facts.preview {
                    for element in Element::ALL {
                        areas[element.index()] =
                            state.draw_element(element, facts, painter, viewport);
                    }
                }
                if !hidden && !facts.preview {
                    state.draw_attack_gauge(painter, viewport);
                }
                state.areas = areas;
            },
        );
    }

    /// Draws a hovered shulker box's contents over the open container.
    pub(super) fn append_namazu_preview(
        &mut self,
        runtime: &UiRuntime,
        nodes: &mut Vec<UiNode>,
        next: &mut u32,
        metrics: TextMetrics,
        content: [f32; 2],
    ) {
        if self.hud.hud_frame.namazu.shulker.is_none() || !runtime.inventory_open() {
            return;
        }
        let element = ui::mod_hud::VanillaElement::ItemTooltips;
        let tooltip = self.hud.hud_elements.states[element.index()];
        let tooltip = tooltip.bounds.filter(|_| tooltip.visible);
        let pointer = runtime.inventory_pointer_gui();
        self.with_namazu(
            nodes,
            next,
            metrics,
            content,
            |_, facts, painter, viewport| {
                if let Some(shulker) = &facts.capture.shulker {
                    let at = preview::position(tooltip, pointer, viewport);
                    preview::draw(painter, shulker, at);
                }
            },
        );
    }

    /// Draws the open Namazu screen over everything else in the game.
    pub(super) fn append_namazu_screen(
        &mut self,
        nodes: &mut Vec<UiNode>,
        next: &mut u32,
        metrics: TextMetrics,
        content: [f32; 2],
    ) {
        self.namazu.hits.clear();
        if self.namazu.screen == NamazuScreen::None {
            return;
        }
        self.with_namazu(
            nodes,
            next,
            metrics,
            content,
            |state, facts, painter, viewport| match state.screen {
                NamazuScreen::None => {}
                NamazuScreen::Settings => state.draw_panel(facts.labels, painter, viewport),
                NamazuScreen::Editor => state.draw_editor(facts.labels, painter, viewport),
            },
        );
    }
}
