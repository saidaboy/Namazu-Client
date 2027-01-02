use super::*;
use std::time::Duration;

use client_presentation::environment::TimeSync;
use client_ui::ui_runtime::presentation::namazu::{
    binds::{KeyBind, NAMED_KEY_LABELS, PadBind},
    config::NamazuConfig,
};

#[test]
fn only_the_command_stays_on_this_device() {
    let mut commands = NamazuCommands::default();
    for line in [
        "hello",
        "/namazuclient",
        "/namazuedit",
        "/namazu now",
        "namazu",
        "/help",
    ] {
        assert!(!commands.take_line(line), "{line}");
        assert!(!commands.0);
    }
    assert!(commands.take_line(" /Namazu "));
    assert!(commands.0);
}

#[test]
fn scrolling_changes_a_zoom_within_its_range() {
    let mut zoom = ZoomInput::default();
    assert_eq!(zoom.magnify(4.0, 0.0), 4.0);
    let closer = zoom.magnify(4.0, 2.0);
    assert!((closer - 4.0 * SCROLL_ZOOM * SCROLL_ZOOM).abs() < 1e-4);
    assert_eq!(zoom.magnify(4.0, 500.0), ZOOM_RANGE[1]);
    // The limit is not overshot, so one notch back is felt at once.
    assert!(zoom.magnify(4.0, -1.0) < ZOOM_RANGE[1]);
    assert_eq!(zoom.magnify(4.0, -500.0), ZOOM_RANGE[0]);
}

#[test]
fn every_key_and_button_has_its_own_bind() {
    assert_eq!(binds::NAMED.len(), NAMED_KEY_LABELS.len());
    let keys = client_shell::physical_input::DESKTOP_KEYS
        .iter()
        .map(|(key, _)| *key)
        .chain(binds::NAMED)
        .chain([
            KeyCode::IntlRo,
            KeyCode::IntlYen,
            KeyCode::KanaMode,
            KeyCode::Convert,
            KeyCode::NonConvert,
            KeyCode::NumpadHash,
            KeyCode::F35,
            KeyCode::Unidentified(bevy::input::keyboard::NativeKeyCode::Windows(0x77)),
        ]);
    let mut seen = Vec::new();
    for key in keys {
        let bind = binds::key_bind(key);
        assert!(!seen.contains(&bind), "{key:?}");
        assert_eq!(KeyBind::from(String::from(bind)), bind, "{key:?}");
        seen.push(bind);
    }
    assert_eq!(binds::key_bind(KeyCode::KeyC), KeyBind::C);
    assert_eq!(
        binds::mouse_bind(MouseButton::Back),
        Some(KeyBind::Mouse(4))
    );
    assert_eq!(
        binds::mouse_bind(client_shell::physical_input::PLATFORM_BACK),
        None
    );
    assert_eq!(binds::pad_bind(GamepadButton::DPadUp), Some(PadBind(11)));
    assert_eq!(
        binds::pad_bind(GamepadButton::RightTrigger2),
        Some(PadBind(16))
    );
}

#[test]
fn clicks_leave_the_count_after_a_second() {
    let mut clicks = ClickCounter::default();
    let at = Duration::from_millis;
    assert_eq!(clicks.sample(at(0), 2), 2);
    assert_eq!(clicks.sample(at(500), 1), 3);
    assert_eq!(clicks.sample(at(999), 0), 3);
    assert_eq!(clicks.sample(at(1_000), 0), 1);
    assert_eq!(clicks.sample(at(1_500), 0), 0);
}

/// Feeds time packets `(ticks, seconds)` and returns the estimate at the last one.
fn tps(packets: &[(i32, f64)], later: f64) -> Option<u32> {
    let mut meter = TickMeter::default();
    let mut shown = None;
    let mut last = None;
    for (number, (ticks, seconds)) in packets.iter().enumerate() {
        last = Some(TimeSync {
            number: number as u64,
            ticks: *ticks,
            received_seconds: *seconds,
        });
        shown = meter.sample(1, last, *seconds);
    }
    if later > 0.0 {
        shown = meter.sample(1, last, packets.last().unwrap().1 + later);
    }
    shown
}

#[test]
fn server_speed_follows_its_clock() {
    assert_eq!(tps(&[(100, 1.0)], 0.0), None);
    assert_eq!(tps(&[(100, 1.0), (120, 2.0), (140, 3.0)], 0.0), Some(200));
    assert_eq!(tps(&[(100, 1.0), (120, 3.0), (140, 5.0)], 0.0), Some(100));
    // Bedrock's own server sends the time much more rarely.
    assert_eq!(tps(&[(0, 0.0), (256, 12.8)], 0.0), Some(200));
    assert_eq!(tps(&[(0, 0.0), (256, 12.8)], 12.0), Some(200));
    // A command that moves the time says nothing about speed.
    assert_eq!(tps(&[(100, 1.0), (120, 2.0), (13_000, 3.0)], 0.0), None);
    assert_eq!(tps(&[(13_000, 1.0), (1_000, 2.0)], 0.0), None);
}

#[test]
fn a_stopped_day_still_shows_a_java_servers_beat() {
    let beat = |step: f64| -> Vec<(i32, f64)> {
        (0..5)
            .map(|index| (6_000, f64::from(index) * step))
            .collect()
    };
    assert_eq!(tps(&beat(1.0), 0.0), Some(200));
    assert_eq!(tps(&beat(1.25), 0.0), Some(160));
    // Packets at any other pace are not that beat.
    assert_eq!(tps(&beat(5.0), 0.0), None);
}

#[test]
fn a_frozen_server_slows_before_its_next_packet() {
    let packets = [(0, 0.0), (20, 1.0), (40, 2.0)];
    assert_eq!(tps(&packets, 0.9), Some(200));
    assert!(tps(&packets, 4.0).unwrap() < 110);
    assert_eq!(tps(&packets, 20.0), None);
}

#[test]
fn a_sword_recharges_over_java_cooldown() {
    let mut charge = combat::AttackCharge::default();
    let sword = Some("minecraft:iron_sword");
    let tick = Duration::from_millis(50);
    charge.advance(tick, sword, false);
    for _ in 0..30 {
        charge.advance(tick, sword, false);
    }
    assert_eq!(charge.advance(tick, sword, false), 1.0);
    assert_eq!(charge.advance(tick, sword, true), 0.0);
    // 20 ticks over 1.6 attacks each second.
    for _ in 0..12 {
        assert!(charge.advance(tick, sword, false) < 1.0);
    }
    assert_eq!(charge.advance(tick, sword, false), 1.0);
    assert_eq!(charge.advance(tick, None, false), 0.0);
    assert_eq!(combat::attack_speed(Some("minecraft:netherite_axe")), 1.0);
    assert_eq!(combat::attack_speed(Some("minecraft:stone")), 4.0);
}

#[test]
fn hold_zoom_follows_the_key_and_the_finger() {
    let mut zoom = ZoomInput::default();
    assert!(!zoom.advance(true, false, false, false));
    assert!(zoom.advance(true, false, true, true));
    assert!(!zoom.advance(true, false, false, false));
    zoom.finger = Some(3);
    zoom.tapped = true;
    assert!(zoom.advance(true, false, false, false));
    zoom.finger = None;
    assert!(!zoom.advance(true, false, false, false));
}

#[test]
fn toggle_zoom_switches_once_for_each_press() {
    let mut zoom = ZoomInput::default();
    assert!(zoom.advance(true, true, true, true));
    assert!(zoom.advance(true, true, false, true));
    assert!(zoom.advance(true, true, false, false));
    zoom.tapped = true;
    assert!(!zoom.advance(true, true, false, false));
    assert!(!zoom.advance(true, true, false, false));
}

#[test]
fn opening_a_screen_ends_the_zoom() {
    let mut zoom = ZoomInput::default();
    assert!(zoom.advance(true, true, true, true));
    assert!(!zoom.advance(false, true, false, false));
    assert!(!zoom.advance(true, true, false, false));
}

#[test]
fn frames_are_counted_over_half_a_second() {
    let mut frames = FrameCounter::default();
    let frame = Duration::from_micros(16_667);
    for _ in 0..29 {
        assert_eq!(frames.sample(frame), None);
    }
    assert_eq!(frames.sample(frame), Some(60));
    assert_eq!(frames.sample(frame), Some(60));
}

#[test]
fn settings_survive_a_restart() {
    let directory = tempfile::tempdir().unwrap();
    let file = store::ConfigFile::new(directory.path());
    assert_eq!(file.read(), None);
    let mut config = NamazuConfig::default();
    config.zoom.factor = 7.5;
    config.armor.vertical = true;
    file.write(&config).unwrap();
    assert_eq!(file.read(), Some(config));
    config.fps = false;
    file.write(&config).unwrap();
    assert_eq!(file.read(), Some(config));
}

/// The open editor releases held buttons every frame, which must not drop what is dragged.
#[test]
fn a_held_mouse_drags_an_element_across_frames() {
    const SIZE: [u32; 2] = [960, 540];
    let draw = |view: &mut UiPresentationResource| {
        view.0
            .build(
                &player_state::PlayerState::new(1),
                &client_ui::ui_runtime::UiRuntime::new(1),
                0,
                SIZE,
                ui::DpiScale::new(1.0).unwrap(),
            )
            .unwrap();
    };
    let mut app = App::new();
    app.add_message::<MouseButtonInput>()
        .init_resource::<PadButtons>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .insert_resource(NamazuCommands(true))
        .insert_resource(UiPresentationResource(Box::new(
            client_ui::test_support::mini_hud_presentation(),
        )))
        .insert_resource(UiRuntimeResource(client_ui::ui_runtime::UiRuntime::new(1)))
        .insert_resource(PlayerRuntime(player_state::PlayerState::new(1)))
        .add_systems(Update, drive_screen);
    let mut window = Window {
        focused: true,
        ..Window::default()
    };
    window.resolution.set(SIZE[0] as f32, SIZE[1] as f32);
    let window = app
        .world_mut()
        .spawn((window, CursorOptions::default(), PrimaryWindow))
        .id();
    app.update();
    let mut view = app.world_mut().resource_mut::<UiPresentationResource>();
    assert_eq!(view.namazu().screen(), NamazuScreen::Editor);
    draw(&mut view);
    let scale = view.effective_gui_scale(SIZE);
    let before = view.namazu().area(Element::Fps).unwrap();
    let mut pointer = Vec2::new(before[0] + 2.0, before[1] + 2.0) * scale;
    let mut edge = Some(ButtonState::Pressed);
    for step in 0..=12 {
        if step == 11 {
            edge = Some(ButtonState::Released);
        } else if (1..=10).contains(&step) {
            pointer += Vec2::new(8.0, 6.0) * scale;
        } else if step == 12 {
            // Moving after the release leaves the element where it was dropped.
            pointer += Vec2::new(90.0, 90.0);
        }
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(pointer));
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.reset_all();
        if let Some(state) = edge.take() {
            if state == ButtonState::Pressed {
                mouse.press(MouseButton::Left);
            }
            app.world_mut().write_message(MouseButtonInput {
                button: MouseButton::Left,
                state,
                window,
            });
        }
        app.update();
        draw(&mut app.world_mut().resource_mut::<UiPresentationResource>());
    }
    let after = app
        .world()
        .resource::<UiPresentationResource>()
        .namazu()
        .area(Element::Fps)
        .unwrap();
    assert!(
        (after[0] - before[0] - 80.0).abs() <= 2.0 && (after[1] - before[1] - 60.0).abs() <= 2.0,
        "{before:?} {after:?}"
    );
}
