//! Drives the Namazu features: chat commands, screen input, zoom, readouts and saved settings.

mod store;
#[cfg(test)]
mod tests;

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use bevy::{
    input::{
        mouse::AccumulatedMouseMotion,
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    time::Real,
    window::{CursorOptions, PrimaryWindow},
};
use client_packs::resource_packs::PackApplication;
use client_presentation::camera::CameraFovInputs;
use client_runtime::network::NetworkHandle;
use client_shell::{
    menu::MenuRuntime,
    physical_input::{release_cursor, set_cursor_capture},
    ui_resources::{UiPresentationResource, UiRuntimeResource, update},
};
use client_state::{ClientFrameSet, PlayerRuntime};
use client_ui::ui_runtime::presentation::namazu::{
    NamazuScreen,
    config::{Element, ZoomKey},
};
use session_world::ClientWorld;

use crate::{modding::module_observations::PingPoll, ui_runtime::touch_pointer::UiTouchStarts};

/// How long frames are counted before the FPS readout changes.
const FPS_WINDOW: Duration = Duration::from_millis(500);

/// The Namazu screen a chat command asked for, until no other screen owns input.
#[derive(Resource, Default)]
pub(crate) struct NamazuCommands(Option<NamazuScreen>);

impl NamazuCommands {
    /// Takes a submitted chat line; whether it was a Namazu command, which servers never see.
    pub(crate) fn take_line(&mut self, line: &str) -> bool {
        let screen = match line.trim().to_ascii_lowercase().as_str() {
            "/namazuclient" => NamazuScreen::Settings,
            "/namazuedit" => NamazuScreen::Editor,
            _ => return false,
        };
        self.0 = Some(screen);
        true
    }
}

/// Zoom controls held across frames.
#[derive(Resource, Default)]
struct ZoomInput {
    /// Switched on by a press, in toggle mode.
    latched: bool,
    /// The finger holding the on-screen button.
    finger: Option<u64>,
    /// A finger landed on the button since the last frame.
    tapped: bool,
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
}

/// Counts drawn frames over [`FPS_WINDOW`].
#[derive(Default)]
struct FrameCounter {
    elapsed: Duration,
    frames: u32,
    shown: Option<u32>,
}

impl FrameCounter {
    fn sample(&mut self, delta: Duration) -> Option<u32> {
        self.elapsed = self.elapsed.saturating_add(delta);
        self.frames = self.frames.saturating_add(1);
        if self.elapsed >= FPS_WINDOW {
            self.shown = Some((f64::from(self.frames) / self.elapsed.as_secs_f64()).round() as u32);
            self.elapsed = Duration::ZERO;
            self.frames = 0;
        }
        self.shown
    }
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
            .add_systems(Startup, store::load)
            .add_systems(
                PreUpdate,
                claim_zoom_button_touches
                    .after(crate::ui_runtime::touch_pointer::emulate_ui_pointer)
                    .before(bevy::input::InputSystems),
            )
            .add_systems(
                Update,
                (drive_screen, drive_zoom, store::save)
                    .chain()
                    .after(crate::runtime::world::reconcile_world_stream_before_physics)
                    .before(ClientFrameSet::RawInput),
            )
            .add_systems(
                Update,
                publish_readouts
                    .after(ClientFrameSet::UiPreparation)
                    .before(ClientFrameSet::UiPublication),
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
    if !was_open && commands.0.is_none() {
        return;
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
    if let Some(screen) = commands.0.take() {
        update(&mut presentation, |view| view.show_namazu(screen));
    } else if keys.just_pressed(KeyCode::Escape) {
        update(&mut presentation, |view| {
            view.show_namazu(NamazuScreen::None)
        });
    }
    let Ok((window, mut cursor)) = windows.single_mut() else {
        return;
    };
    if was_open && presentation.namazu().screen() != NamazuScreen::None {
        let point = window.cursor_position().and_then(|point| {
            presentation.unfitted_hud_gui_point(
                point.to_array(),
                [window.physical_width(), window.physical_height()],
                window.scale_factor(),
            )
        });
        let (pressed, held) = mouse.as_deref().map_or((false, false), |mouse| {
            (
                mouse.just_pressed(MouseButton::Left),
                mouse.pressed(MouseButton::Left),
            )
        });
        update(&mut presentation, |view| {
            view.namazu_pointer(point, pressed, held)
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

fn key_code(key: ZoomKey) -> KeyCode {
    match key {
        ZoomKey::C => KeyCode::KeyC,
        ZoomKey::Z => KeyCode::KeyZ,
        ZoomKey::X => KeyCode::KeyX,
        ZoomKey::V => KeyCode::KeyV,
        ZoomKey::G => KeyCode::KeyG,
        ZoomKey::R => KeyCode::KeyR,
    }
}

/// Magnifies the camera while the zoom key or button asks for it.
#[allow(
    clippy::too_many_arguments,
    reason = "The Bevy system combines key, touch and screen ownership."
)]
fn drive_zoom(
    mut zoom: ResMut<ZoomInput>,
    keys: Res<ButtonInput<KeyCode>>,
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
    let key = key_code(config.key);
    let active = zoom.advance(
        available,
        config.toggle,
        keys.just_pressed(key),
        keys.pressed(key),
    );
    let touch = launcher::TOUCH_PRIMARY || presentation.touch_controls_enabled();
    update(&mut presentation, |view| {
        view.namazu_mut().set_zoom_state(active, touch)
    });
    if let Some(mut fov) = fov {
        let magnification = if active { config.factor } else { 1.0 };
        if fov.zoom != magnification {
            fov.zoom = magnification;
        }
    }
}

/// Publishes FPS and the core's measured round trip, sampling only what is shown.
fn publish_readouts(
    time: Res<Time<Real>>,
    world: Option<Res<ClientWorld>>,
    network: Option<Res<NetworkHandle<PackApplication>>>,
    mut presentation: ResMut<UiPresentationResource>,
    mut frames: Local<FrameCounter>,
    mut poll: Local<PingPoll>,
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
    update(&mut presentation, |view| {
        view.namazu_mut().set_readouts(fps, ping)
    });
}
