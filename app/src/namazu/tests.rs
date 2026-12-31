use super::*;
use client_ui::ui_runtime::presentation::namazu::config::NamazuConfig;

#[test]
fn only_the_two_commands_stay_on_this_device() {
    let mut commands = NamazuCommands::default();
    for line in [
        "hello",
        "/namazu",
        "/namazuclient now",
        "namazuedit",
        "/help",
    ] {
        assert!(!commands.take_line(line), "{line}");
        assert_eq!(commands.0, None);
    }
    assert!(commands.take_line("/namazuclient"));
    assert_eq!(commands.0, Some(NamazuScreen::Settings));
    assert!(commands.take_line(" /NamazuEdit "));
    assert_eq!(commands.0, Some(NamazuScreen::Editor));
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
