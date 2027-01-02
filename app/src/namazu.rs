//! Drives the Namazu features: the chat command, screen input, zoom, readouts and saved settings.

mod binds;
mod combat;
mod meters;
mod store;
#[cfg(test)]
mod tests;

use std::{path::PathBuf, time::Instant};

use bevy::{
    input::{
        ButtonState,
        mouse::{
            AccumulatedMouseMotion, AccumulatedMouseScroll, MouseButtonInput, MouseScrollUnit,
        },
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    time::Real,
    window::{CursorOptions, PrimaryWindow},
};
use client_packs::resource_packs::PackApplication;
use client_presentation::{camera::CameraFovInputs, environment::WorldClock};
use client_runtime::network::NetworkHandle;
use client_shell::{
    menu::MenuRuntime,
    physical_input::{release_cursor, set_cursor_capture},
    ui_resources::{UiPresentationResource, UiRuntimeResource, update},
};
use client_state::{ClientFrameSet, PlayerRuntime, SemanticInputSnapshot};
use client_ui::ui_runtime::presentation::namazu::{
    NamazuScreen, Readouts,
    binds::BindSlot,
    config::{Element, ZOOM_RANGE},
};
use render_scene::WorldFullbright;
use semantic_input::Action;
use session_world::{ClientWorld, FatalError};

use crate::{
    modding::module_observations::PingPoll, semantic_controls::ReservedControls,
    ui_runtime::touch_pointer::UiTouchStarts,
};
use binds::PadButtons;
use meters::{ClickCounter, FrameCounter, TickMeter};

/// How much one wheel notch changes the zoom while zoomed.
const SCROLL_ZOOM: f32 = 1.15;
/// Touchpad pixels that count as one wheel notch.
const NOTCH_PIXELS: f32 = 40.0;

/// Whether the chat command asked for the editor, until no other screen owns input.
#[derive(Resource, Default)]
pub(crate) struct NamazuCommands(bool);

impl NamazuCommands {
    /// Takes a submitted chat line; whether it was a Namazu command, which servers never see.
    pub(crate) fn take_line(&mut self, line: &str) -> bool {
        let ours = line.trim().eq_ignore_ascii_case("/namazu");
        self.0 |= ours;
        ours
    }
}

/// Zoom controls held across frames.
#[derive(Resource)]
struct ZoomInput {
    /// Switched on by a press, in toggle mode.
    latched: bool,
    /// The finger holding the on-screen button.
    finger: Option<u64>,
    /// A finger landed on the button since the last frame.
    tapped: bool,
    /// What the wheel did to the magnification since this zoom began.
    scrolled: f32,
}

impl Default for ZoomInput {
    fn default() -> Self {
        Self {
            latched: false,
            finger: None,
            tapped: false,
            scrolled: 1.0,
        }
    }
}

impl ZoomInput {
    /// Advances one frame and returns whether the view is zoomed.
    fn advance(&mut self, available: bool, toggle: bool, pressed: bool, held: bool) -> bool {
        let pressed = std::mem::take(&mut self.tapped) || pressed;
        if !available {
            *self = Self::default();
            return false;
        }
        if !toggle {
            self.latched = false;
            return held || self.finger.is_some();
        }
        self.latched ^= pressed;
        self.latched
    }

    /// The magnification of a zoomed view that starts at `factor`, after `notches` of scrolling.
    fn magnify(&mut self, factor: f32, notches: f32) -> f32 {
        let wanted = factor * self.scrolled * SCROLL_ZOOM.powf(notches);
        let shown = wanted.clamp(ZOOM_RANGE[0], ZOOM_RANGE[1]);
        self.scrolled = shown / factor;
        shown
    }
}

/// How often an action was pressed this frame; a desktop batch keeps repeated clicks apart.
fn presses(input: &SemanticInputSnapshot, action: Action) -> usize {
    let batched = input
        .snapshot()
        .and_then(|frame| frame.ordered.as_ref())
        .map_or(0, |ordered| {
            ordered
                .events()
                .iter()
                .filter(|event| event.action == action && event.pressed)
                .count()
        });
    batched.max(usize::from(input.phase(action).pressed))
}

pub(crate) struct NamazuPlugin {
    /// The directory of the player's other settings files.
    pub config_root: PathBuf,
}

impl Plugin for NamazuPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(store::ConfigFile::new(&self.config_root))
            .init_resource::<NamazuCommands>()
            .init_resource::<ZoomInput>()
            .init_resource::<PadButtons>()
            .init_resource::<ReservedControls>()
            .add_systems(Startup, store::load)
            .add_systems(
                PreUpdate,
                claim_zoom_button_touches
                    .after(crate::ui_runtime::touch_pointer::emulate_ui_pointer)
                    .before(bevy::input::InputSystems),
            )
            .add_systems(
                Update,
                (binds::sample_pads, drive_screen, drive_zoom, store::save)
                    .chain()
                    .after(crate::runtime::world::reconcile_world_stream_before_physics)
                    .before(ClientFrameSet::RawInput),
            )
            .add_systems(
                Update,
                (
                    combat::drive_combat
                        .after(ClientFrameSet::Interaction)
                        .before(ClientFrameSet::ActorPreparation),
                    publish_fullbright
                        .after(ClientFrameSet::NetworkSend)
                        .before(ClientFrameSet::UiPreparation),
                    publish_readouts
                        .after(ClientFrameSet::UiPreparation)
                        .before(ClientFrameSet::UiPublication),
                ),
            );
    }
}

/// Whether a screen other than Namazu's own takes the player's input.
fn other_screen_open(
    presentation: &UiPresentationResource,
    player: &PlayerRuntime,
    ui: &UiRuntimeResource,
    menu: Option<&MenuRuntime>,
) -> bool {
    menu.map_or_else(
        || ui.ui_focused(player),
        |menu| presentation.base_absorbs_gameplay_input(player, ui, menu),
    )
}

/// Opens a requested screen, routes the pointer to an open one, and keeps both from the game.
#[allow(
    clippy::too_many_arguments,
    reason = "The Bevy system routes separate input resources to one screen."
)]
fn drive_screen(
    mut commands: ResMut<NamazuCommands>,
    mut left_button: MessageReader<MouseButtonInput>,
    mut left_held: Local<bool>,
    pads: Res<PadButtons>,
    mut presentation: ResMut<UiPresentationResource>,
    ui: Res<UiRuntimeResource>,
    player: Res<PlayerRuntime>,
    menu: Option<Res<MenuRuntime>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: Option<ResMut<ButtonInput<MouseButton>>>,
    mut motion: Option<ResMut<AccumulatedMouseMotion>>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut focus: Option<ResMut<client_state::CursorFocus>>,
) {
    let was_open = presentation.namazu().screen() != NamazuScreen::None;
    if !was_open && !commands.0 {
        left_button.clear();
        *left_held = false;
        return;
    }
    // An open screen releases every held button each frame, so the raw edges say whether the
    // pointer still drags.
    for event in left_button.read() {
        if event.button == MouseButton::Left {
            *left_held = event.state == ButtonState::Pressed;
        }
    }
    let blocked = other_screen_open(&presentation, &player, &ui, menu.as_deref());
    if blocked {
        // A pause menu or a server's form takes over; a request waits for chat to close.
        if was_open {
            update(&mut presentation, |view| {
                view.show_namazu(NamazuScreen::None)
            });
        }
        return;
    }
    let capturing = presentation.namazu().capturing();
    if std::mem::take(&mut commands.0) {
        *left_held = false;
        update(&mut presentation, |view| {
            view.show_namazu(NamazuScreen::Editor)
        });
    } else if let Some(slot) = capturing {
        capture_bind(slot, &mut presentation, &keys, mouse.as_deref(), &pads);
    } else if keys.just_pressed(KeyCode::Escape) {
        update(&mut presentation, |view| {
            view.show_namazu(NamazuScreen::None)
        });
    }
    let Ok((window, mut cursor)) = windows.single_mut() else {
        return;
    };
    if !window.focused {
        *left_held = false;
    }
    if was_open && presentation.namazu().screen() != NamazuScreen::None {
        let point = window.cursor_position().and_then(|point| {
            presentation.unfitted_hud_gui_point(
                point.to_array(),
                [window.physical_width(), window.physical_height()],
                window.scale_factor(),
            )
        });
        let pressed = mouse
            .as_deref()
            .is_some_and(|mouse| mouse.just_pressed(MouseButton::Left));
        update(&mut presentation, |view| {
            view.namazu_pointer(point, pressed, *left_held)
        });
    }
    let open = presentation.namazu().screen() != NamazuScreen::None;
    if let Some(mouse) = mouse.as_mut() {
        mouse.clear();
    }
    if let Some(motion) = motion.as_mut() {
        motion.delta = Vec2::ZERO;
    }
    if open {
        release_cursor(&mut cursor);
        keys.clear();
    } else {
        // Escape closed this screen, so it must not open the pause menu too.
        keys.reset(KeyCode::Escape);
        if window.focused {
            if let Some(focus) = focus.as_deref_mut() {
                focus.authorize_screen_return();
            }
            set_cursor_capture(&mut cursor, true);
        }
    }
}

/// Gives the waiting bind the first control pressed this frame. Escape gives up, and a left click
/// is left to the panel's own buttons.
fn capture_bind(
    slot: BindSlot,
    presentation: &mut ResMut<UiPresentationResource>,
    keys: &ButtonInput<KeyCode>,
    mouse: Option<&ButtonInput<MouseButton>>,
    pads: &PadButtons,
) {
    if keys.just_pressed(KeyCode::Escape) {
        update(presentation, |view| view.namazu_mut().cancel_capture());
        return;
    }
    match slot {
        BindSlot::Key => {
            let key = keys.get_just_pressed().next().copied().map(binds::key_bind);
            let button = || {
                mouse?
                    .get_just_pressed()
                    .filter(|button| **button != MouseButton::Left)
                    .find_map(|button| binds::mouse_bind(*button))
            };
            if let Some(bind) = key.or_else(button) {
                update(presentation, |view| view.namazu_mut().bind_key(bind));
            }
        }
        BindSlot::Pad => {
            if let Some(bind) = pads.first_pressed() {
                update(presentation, |view| view.namazu_mut().bind_pad(bind));
            }
        }
    }
}

/// Keeps fingers that land on the zoom button from steering the camera.
#[allow(
    clippy::too_many_arguments,
    reason = "The Bevy system reads touch, window and screen ownership separately."
)]
fn claim_zoom_button_touches(
    mut touches: MessageReader<TouchInput>,
    mut zoom: ResMut<ZoomInput>,
    mut claimed: ResMut<UiTouchStarts>,
    windows: Query<&Window, With<PrimaryWindow>>,
    presentation: Res<UiPresentationResource>,
    ui: Res<UiRuntimeResource>,
    player: Res<PlayerRuntime>,
    menu: Option<Res<MenuRuntime>>,
) {
    if touches.is_empty() {
        return;
    }
    let playing = presentation.namazu().screen() == NamazuScreen::None
        && !presentation.mod_ui().personal_modal_open()
        && !other_screen_open(&presentation, &player, &ui, menu.as_deref());
    let button = presentation
        .namazu()
        .area(Element::ZoomButton)
        .filter(|_| playing);
    let window = windows.single().ok();
    for touch in touches.read() {
        match touch.phase {
            TouchPhase::Started => {
                let point = window.and_then(|window| {
                    presentation.unfitted_hud_gui_point(
                        touch.position.to_array(),
                        [window.physical_width(), window.physical_height()],
                        window.scale_factor(),
                    )
                });
                let inside = button.zip(point).is_some_and(|([x, y, w, h], point)| {
                    (x..x + w).contains(&point[0]) && (y..y + h).contains(&point[1])
                });
                if inside {
                    claimed.0.push(touch.id);
                    if zoom.finger.is_none() {
                        zoom.finger = Some(touch.id);
                        zoom.tapped = true;
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled if zoom.finger == Some(touch.id) => {
                zoom.finger = None;
            }
            _ => {}
        }
    }
}

/// Magnifies the camera while the zoom key or button asks for it, and lets the wheel change how
/// much.
#[allow(
    clippy::too_many_arguments,
    reason = "The Bevy system combines key, touch and screen ownership."
)]
fn drive_zoom(
    mut zoom: ResMut<ZoomInput>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    pads: Res<PadButtons>,
    mut scroll: Option<ResMut<AccumulatedMouseScroll>>,
    mut reserved: ResMut<ReservedControls>,
    mut presentation: ResMut<UiPresentationResource>,
    ui: Res<UiRuntimeResource>,
    player: Res<PlayerRuntime>,
    menu: Option<Res<MenuRuntime>>,
    world: Option<Res<ClientWorld>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    fov: Option<ResMut<CameraFovInputs>>,
) {
    let config = presentation.namazu().config().zoom;
    let available = config.enabled
        && world.is_some_and(|world| world.stream().is_some())
        && windows.single().is_ok_and(|window| window.focused)
        && !presentation.mod_ui().personal_modal_open()
        && !other_screen_open(&presentation, &player, &ui, menu.as_deref());
    let mouse = mouse.as_deref();
    let matches_key = |key: &KeyCode| Some(binds::key_bind(*key)) == config.key;
    let matches_button =
        |button: &MouseButton| config.key.is_some() && binds::mouse_bind(*button) == config.key;
    // Naming every held key is only worth it while one could zoom.
    let (pressed, held) = if available {
        (
            keys.get_just_pressed().any(matches_key)
                || mouse.is_some_and(|mouse| mouse.get_just_pressed().any(matches_button))
                || config.pad.is_some_and(|bind| pads.pressed(bind)),
            keys.get_pressed().any(matches_key)
                || mouse.is_some_and(|mouse| mouse.get_pressed().any(matches_button))
                || config.pad.is_some_and(|bind| pads.held(bind)),
        )
    } else {
        (false, false)
    };
    let active = zoom.advance(available, config.toggle, pressed, held);
    // Every controller button already does something, so the bound one only zooms.
    let pad = config.pad.filter(|_| available).map(|bind| bind.0);
    if reserved.scroll != active || !reserved.pads.iter().copied().eq(pad) {
        reserved.scroll = active;
        reserved.pads = pad.into_iter().collect();
    }
    let magnification = if active {
        let notches = scroll.as_mut().map_or(0.0, |scroll| {
            let delta = std::mem::take(&mut scroll.delta).y;
            match scroll.unit {
                MouseScrollUnit::Line => delta,
                MouseScrollUnit::Pixel => delta / NOTCH_PIXELS,
            }
        });
        zoom.magnify(config.factor, notches)
    } else {
        zoom.scrolled = 1.0;
        1.0
    };
    let touch = launcher::TOUCH_PRIMARY || presentation.touch_controls_enabled();
    update(&mut presentation, |view| {
        view.namazu_mut().set_zoom_state(active, touch)
    });
    if let Some(mut fov) = fov
        && fov.zoom != magnification
    {
        fov.zoom = magnification;
    }
}

/// Lights the whole world while a session runs and the player wants it.
fn publish_fullbright(
    presentation: Res<UiPresentationResource>,
    world: Option<Res<ClientWorld>>,
    fatal_error: Option<Res<FatalError>>,
    lighting: Option<ResMut<WorldFullbright>>,
) {
    let enabled = presentation.namazu().config().fullbright
        && world.is_some_and(|world| world.session.is_some())
        && fatal_error.is_none_or(|fatal| fatal.0.is_none());
    if let Some(mut lighting) = lighting
        && lighting.0 != enabled
    {
        lighting.0 = enabled;
    }
}

/// Publishes the one-line readouts, polling the core only while ping is shown.
#[allow(
    clippy::too_many_arguments,
    reason = "The Bevy system gathers one line from each source."
)]
fn publish_readouts(
    time: Res<Time<Real>>,
    world: Option<Res<ClientWorld>>,
    network: Option<Res<NetworkHandle<PackApplication>>>,
    clock: Option<Res<WorldClock>>,
    input: Res<SemanticInputSnapshot>,
    mut presentation: ResMut<UiPresentationResource>,
    mut frames: Local<FrameCounter>,
    mut poll: Local<PingPoll>,
    mut ticks: Local<TickMeter>,
    mut clicks: Local<[ClickCounter; 2]>,
) {
    let fps = frames.sample(time.delta());
    let authority = world
        .as_deref()
        .and_then(|world| world.stream())
        .filter(|_| presentation.namazu().config().ping)
        .map(|stream| stream.authority());
    let ping = match authority {
        Some(authority) => poll.sample(
            authority.actor_session_id(),
            authority.local_player_runtime_id(),
            network
                .as_deref()
                .and_then(|network| network.core_socket_dir()),
            Instant::now(),
        ),
        // Outside a world there is no server to measure.
        None => poll.sample(0, 0, None, Instant::now()),
    };
    let connected = world.is_some_and(|world| world.stream().is_some());
    let tps_tenths = clock.filter(|_| connected).and_then(|clock| {
        ticks.sample(
            clock.session_generation(),
            clock.last_sync(),
            time.elapsed_secs_f64(),
        )
    });
    let now = time.elapsed();
    let [attacks, uses] = &mut *clicks;
    let cps = [
        attacks.sample(now, presses(&input, Action::Attack)),
        uses.sample(now, presses(&input, Action::Use)),
    ];
    update(&mut presentation, |view| {
        view.namazu_mut().set_readouts(Readouts {
            fps,
            ping,
            tps_tenths,
            cps,
        })
    });
}
