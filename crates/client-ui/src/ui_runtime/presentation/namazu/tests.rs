use super::super::publish::namazu::{
    EffectLine, NamazuCapture, PreviewStack, SHULKER_SLOTS, ShulkerPreview, WornItem, roman,
    time_left,
};
use super::config::{
    ArmorConfig, ArmorSlots, DurabilityDisplay, Placement, SCALE_RANGE, ZOOM_RANGE,
};
use super::*;
use ui::DpiScale;

const SIZE: [u32; 2] = [960, 540];

/// A presentation whose HUD has two worn pieces and three totems to show.
fn presentation() -> UiPresentationRuntime {
    let mut presentation = crate::test_support::mini_hud_presentation();
    let worn = |left| {
        Some(WornItem {
            icon: None,
            durability: Some([left, 363]),
        })
    };
    presentation.hud.hud_frame.namazu = NamazuCapture {
        armor: [worn(363), None, worn(12), None],
        totems: 3,
        ..Default::default()
    };
    presentation
}

/// Draws one frame and saves it when snapshots are requested.
fn draw(presentation: &mut UiPresentationRuntime, name: &str) {
    let player = player_state::PlayerState::new(1);
    let runtime = UiRuntime::new(1);
    let frame = presentation
        .build(&player, &runtime, 0, SIZE, DpiScale::new(1.0).unwrap())
        .unwrap();
    super::super::forms::snapshot::write(&frame, name);
}

/// The middle of the drawn control that does `hit`.
fn control(presentation: &UiPresentationRuntime, hit: Hit) -> [f32; 2] {
    let (area, _) = presentation
        .namazu
        .hits
        .iter()
        .rev()
        .find(|(_, drawn)| *drawn == hit)
        .unwrap_or_else(|| panic!("{hit:?} is not drawn"));
    [area[0] + area[2] / 2.0, area[1] + area[3] / 2.0]
}

fn click(presentation: &mut UiPresentationRuntime, hit: Hit) {
    let point = control(presentation, hit);
    assert!(presentation.namazu_pointer(Some(point), true, true));
    presentation.namazu_pointer(Some(point), false, false);
}

#[test]
fn a_saved_configuration_reads_back() {
    let mut config = NamazuConfig::default();
    config.zoom.factor = 12.5;
    config.armor.durability = DurabilityDisplay::Percent;
    config.layout.totem.scale = 2.5;
    assert_eq!(NamazuConfig::from_json(&config.to_json()), Some(config));
}

#[test]
fn odd_saved_values_are_brought_in_range() {
    let config = NamazuConfig::from_json(
        r#"{"zoom":{"factor":900.0},"layout":{"fps":{"anchor":[9.0,0.0],"pivot":[0.0,0.0],"offset":[4.0,4.0],"scale":99.0}}}"#,
    )
    .unwrap();
    assert_eq!(config.zoom.factor, ZOOM_RANGE[1]);
    assert_eq!(config.layout.fps.scale, SCALE_RANGE[1]);
    assert_eq!(config.layout.fps.anchor, [1.0, 0.0]);
    // What an older file leaves out keeps its default.
    assert!(config.armor.enabled);
    assert_eq!(NamazuConfig::from_json("not json"), None);
}

#[test]
fn a_moved_element_stays_where_it_was_put() {
    let viewport = [480.0, 270.0];
    for rect in [
        [4.0, 9.0, 60.0, 22.0],
        [210.0, 120.0, 60.0, 22.0],
        [418.0, 246.0, 60.0, 22.0],
    ] {
        let placement = Placement::at(rect, viewport, 1.0);
        let drawn = placement.resolve([rect[2], rect[3]], viewport);
        for (drawn, wanted) in drawn.into_iter().zip(rect) {
            assert!((drawn - wanted).abs() < 0.01, "{drawn} {wanted}");
        }
        // A smaller screen still shows all of it.
        let [x, y, width, height] = placement.resolve([rect[2], rect[3]], [200.0, 100.0]);
        assert!(x >= 0.0 && y >= 0.0 && x + width <= 200.0 && y + height <= 100.0);
    }
}

#[test]
fn armor_slots_follow_the_players_choice() {
    let worn = Some(WornItem {
        icon: None,
        durability: None,
    });
    let armor = [worn, None, None, worn];
    let shown = |slots, reversed, armor: &[Option<WornItem>; 4]| -> Vec<usize> {
        let config = ArmorConfig {
            slots,
            reversed,
            ..Default::default()
        };
        hud::armor_slots(&config, armor, false)
            .into_iter()
            .map(|(piece, _)| piece)
            .collect()
    };
    assert_eq!(shown(ArmorSlots::Worn, false, &armor), [0, 3]);
    assert_eq!(shown(ArmorSlots::Worn, true, &armor), [3, 0]);
    assert_eq!(shown(ArmorSlots::AllWhenWorn, false, &armor), [0, 1, 2, 3]);
    assert!(shown(ArmorSlots::AllWhenWorn, false, &[None; 4]).is_empty());
    assert_eq!(shown(ArmorSlots::Always, false, &[None; 4]), [0, 1, 2, 3]);
}

#[test]
fn durability_is_stated_and_warned_about() {
    let left = |left| Some([left, 400]);
    assert_eq!(
        hud::durability_text(DurabilityDisplay::Number, left(399)).as_deref(),
        Some("399")
    );
    assert_eq!(
        hud::durability_text(DurabilityDisplay::Percent, left(1)).as_deref(),
        Some("1%")
    );
    assert_eq!(hud::durability_text(DurabilityDisplay::Bar, left(9)), None);
    assert!(hud::nearly_broken(left(20)));
    assert!(!hud::nearly_broken(left(21)));
    assert!(!hud::nearly_broken(None));
}

#[test]
fn every_dyed_shulker_box_has_its_own_tint() {
    let mut tints: Vec<_> = assets::block_entity_geometry::SHULKER_COLORS
        .into_iter()
        .map(preview::tint)
        .collect();
    let count = tints.len();
    tints.sort_unstable();
    tints.dedup();
    assert_eq!(tints.len(), count);
}

#[test]
fn the_preview_stays_on_screen_and_off_the_tooltip() {
    let viewport = [480.0, 270.0];
    let below = preview::position(Some([100.0, 40.0, 80.0, 20.0]), None, viewport);
    assert_eq!(below, [100.0, 62.0]);
    let above = preview::position(Some([100.0, 230.0, 80.0, 20.0]), None, viewport);
    assert_eq!(above[1] + preview::SIZE[1] + 2.0, 230.0);
    let edge = preview::position(None, Some([479.0, 2.0]), viewport);
    assert_eq!(edge, [viewport[0] - preview::SIZE[0], 0.0]);
}

#[test]
fn both_languages_have_every_word_and_english_covers_a_plain_font() {
    assert_eq!(Labels::for_font(|_| true), &labels::JAPANESE);
    assert_eq!(Labels::for_font(|c| c.is_ascii()), &labels::ENGLISH);
}

#[test]
fn the_panel_switches_features_and_changes_the_zoom() {
    let mut presentation = presentation();
    assert!(presentation.show_namazu(NamazuScreen::Settings));
    assert!(presentation.mod_ui().personal_modal_open());
    draw(&mut presentation, "namazu-settings-armor");
    click(&mut presentation, Hit::Toggle(Feature::Fps));
    assert!(!presentation.namazu().config().fps);
    let saved = presentation.namazu_mut().take_unsaved().unwrap();
    assert!(!saved.fps);
    assert_eq!(presentation.namazu_mut().take_unsaved(), None);

    click(&mut presentation, Hit::Select(Feature::Zoom));
    draw(&mut presentation, "namazu-settings-zoom");
    click(&mut presentation, Hit::Step(Choice::ZoomFactor, 1));
    assert_eq!(presentation.namazu().config().zoom.factor, 4.5);
    // The slider follows the pointer past its end, and saves once released.
    let slider = control(&presentation, Hit::ZoomSlider);
    presentation.namazu_pointer(Some(slider), true, true);
    presentation.namazu_pointer(Some([9_000.0, slider[1]]), false, true);
    assert_eq!(presentation.namazu_mut().take_unsaved(), None);
    presentation.namazu_pointer(None, false, false);
    let saved = presentation.namazu_mut().take_unsaved().unwrap();
    assert_eq!(saved.zoom.factor, ZOOM_RANGE[1]);

    draw(&mut presentation, "namazu-settings-zoomed");
    click(&mut presentation, Hit::ResetAll);
    assert_eq!(*presentation.namazu().config(), NamazuConfig::default());
    draw(&mut presentation, "namazu-settings-reset");
    click(&mut presentation, Hit::Close);
    assert_eq!(presentation.namazu().screen(), NamazuScreen::None);
    assert!(!presentation.mod_ui().personal_modal_open());
}

#[test]
fn the_editor_moves_and_resizes_an_element() {
    let mut presentation = presentation();
    presentation.show_namazu(NamazuScreen::Editor);
    draw(&mut presentation, "namazu-editor");
    let before = presentation.namazu().area(Element::Armor).unwrap();
    let grab = [before[0] + 5.0, before[1] + 5.0];
    presentation.namazu_pointer(Some(grab), true, true);
    presentation.namazu_pointer(Some([grab[0] - 40.0, grab[1] - 60.0]), false, true);
    presentation.namazu_pointer(None, false, false);
    draw(&mut presentation, "namazu-editor-moved");
    let moved = presentation.namazu().area(Element::Armor).unwrap();
    assert!((moved[0] - (before[0] - 40.0)).abs() <= 1.0);
    assert!((moved[1] - (before[1] - 60.0)).abs() <= 1.0);

    click(&mut presentation, Hit::Resize(1));
    draw(&mut presentation, "namazu-editor-larger");
    let larger = presentation.namazu().area(Element::Armor).unwrap();
    assert!((larger[2] / moved[2] - 1.1).abs() < 0.01);
    assert!((larger[0] - moved[0]).abs() < 0.5 && (larger[1] - moved[1]).abs() < 0.5);

    let corner = [larger[0] + larger[2], larger[1] + larger[3]];
    presentation.namazu_pointer(Some(corner), true, true);
    let wide = [corner[0] + larger[2], corner[1] + larger[3]];
    presentation.namazu_pointer(Some(wide), false, true);
    presentation.namazu_pointer(None, false, false);
    let scale = presentation.namazu().config().layout.armor.scale;
    assert!((scale - 2.2).abs() < 0.051, "{scale}");

    draw(&mut presentation, "namazu-editor-resized");
    click(&mut presentation, Hit::UndoLayout);
    assert_eq!(
        presentation.namazu().config().layout,
        NamazuConfig::default().layout
    );
}

/// A drag that begins on the element under the pointer, held over several samples.
#[test]
fn the_editor_follows_a_held_drag() {
    let mut presentation = presentation();
    presentation.show_namazu(NamazuScreen::Editor);
    draw(&mut presentation, "namazu-editor-drag");
    let before = presentation.namazu().area(Element::Totem).unwrap();
    let grab = [before[0] + 2.0, before[1] + 2.0];
    presentation.namazu_pointer(Some(grab), true, true);
    for step in 1..=10 {
        let point = [grab[0] - 3.0 * step as f32, grab[1] - 5.0 * step as f32];
        presentation.namazu_pointer(Some(point), false, true);
        draw(&mut presentation, "namazu-editor-dragging");
    }
    presentation.namazu_pointer(None, false, false);
    draw(&mut presentation, "namazu-editor-dragged");
    let after = presentation.namazu().area(Element::Totem).unwrap();
    assert!(
        (after[0] - (before[0] - 30.0)).abs() <= 2.0,
        "{before:?} {after:?}"
    );
    assert!(
        (after[1] - (before[1] - 50.0)).abs() <= 2.0,
        "{before:?} {after:?}"
    );
}

/// No default hides another, and where elements do overlap the smaller one is grabbed.
#[test]
fn every_default_element_can_be_dragged() {
    let mut presentation = presentation();
    presentation.show_namazu(NamazuScreen::Editor);
    draw(&mut presentation, "namazu-editor-every");
    for element in Element::ALL {
        let Some(area) = presentation.namazu().area(element) else {
            continue;
        };
        let grab = [area[0] + 2.0, area[1] + 2.0];
        presentation.namazu_pointer(Some(grab), true, true);
        assert_eq!(presentation.namazu().selected, Some(element));
        presentation.namazu_pointer(None, false, false);
    }
}

#[test]
fn the_middle_button_lists_the_modules_and_leads_back() {
    let mut presentation = presentation();
    presentation.show_namazu(NamazuScreen::Editor);
    draw(&mut presentation, "namazu-editor-modules");
    let middle = control(&presentation, Hit::OpenModules);
    let [width, height] = presentation.namazu().viewport;
    assert!((middle[0] - width / 2.0).abs() < 0.5 && (middle[1] - height / 2.0).abs() < 0.5);
    click(&mut presentation, Hit::OpenModules);
    assert_eq!(presentation.namazu().screen(), NamazuScreen::Settings);
    draw(&mut presentation, "namazu-modules");
    for feature in Feature::ALL {
        let on = presentation.namazu().config().enabled(feature);
        click(&mut presentation, Hit::Toggle(feature));
        assert_eq!(presentation.namazu().config().enabled(feature), !on);
        draw(&mut presentation, "namazu-modules-toggled");
    }
    click(&mut presentation, Hit::OpenEditor);
    assert_eq!(presentation.namazu().screen(), NamazuScreen::Editor);
    assert!(presentation.mod_ui().personal_modal_open());
}

#[test]
fn a_bind_waits_for_one_press() {
    let mut presentation = presentation();
    presentation.show_namazu(NamazuScreen::Settings);
    draw(&mut presentation, "namazu-bind");
    click(&mut presentation, Hit::Select(Feature::Zoom));
    draw(&mut presentation, "namazu-bind-zoom");
    click(&mut presentation, Hit::Capture(BindSlot::Key));
    assert_eq!(presentation.namazu().capturing(), Some(BindSlot::Key));
    draw(&mut presentation, "namazu-bind-waiting");
    presentation.namazu_mut().bind_key(KeyBind::Mouse(4));
    assert_eq!(presentation.namazu().capturing(), None);
    let saved = presentation.namazu_mut().take_unsaved().unwrap();
    assert_eq!(saved.zoom.key, Some(KeyBind::Mouse(4)));
    draw(&mut presentation, "namazu-bind-done");
    click(&mut presentation, Hit::Capture(BindSlot::Pad));
    presentation.namazu_mut().bind_pad(PadBind(15));
    draw(&mut presentation, "namazu-bind-pad");
    click(&mut presentation, Hit::ClearBind(BindSlot::Key));
    let zoom = presentation.namazu().config().zoom;
    assert_eq!((zoom.key, zoom.pad), (None, Some(PadBind(15))));
    let config = *presentation.namazu().config();
    assert_eq!(NamazuConfig::from_json(&config.to_json()), Some(config));
}

#[test]
fn a_bind_saved_by_the_first_version_still_works() {
    let config = NamazuConfig::from_json(r#"{"zoom":{"key":"z","factor":3.0}}"#).unwrap();
    assert_eq!(config.zoom.key, Some(KeyBind::Key(0x1d)));
    assert_eq!(config.zoom.key.unwrap().label(), "Z");
    assert_eq!(config.zoom.factor, 3.0);
}

#[test]
fn effects_state_their_level_and_time_left() {
    assert_eq!(time_left(20 * 118), "01:58");
    assert_eq!(time_left(41), "00:03");
    assert_eq!(time_left(20 * 60 * 100), "100:00");
    let levels = [1, 2, 4, 5, 9, 14, 40].map(roman);
    assert_eq!(levels, ["I", "II", "IV", "V", "IX", "XIV", "XL"]);
}

#[test]
fn effects_and_the_inventory_draw_where_the_layout_puts_them() {
    let mut presentation = presentation();
    presentation.hud.hud_frame.namazu.effects = vec![
        EffectLine {
            name: "暗視".into(),
            time: "∞".into(),
            icon: Some(assets::HudTextureRole::EffectIconNightVision),
        },
        EffectLine {
            name: "衝撃吸収".into(),
            time: "01:58".into(),
            icon: Some(assets::HudTextureRole::EffectIconAbsorption),
        },
    ];
    let mut slots = vec![None; 27];
    slots[3] = Some(PreviewStack {
        icon: None,
        count: 12,
        durability: None,
    });
    presentation.hud.hud_frame.namazu.carried = Some(slots.into());
    draw(&mut presentation, "namazu-hud");
    let [width, height] = presentation.namazu().viewport;
    let effects = presentation.namazu().area(Element::Effects).unwrap();
    assert!((effects[0] + effects[2] - (width - 3.0)).abs() < 1.0);
    assert!(effects[1] < 10.0 && effects[3] > 40.0);
    let carried = presentation.namazu().area(Element::Inventory).unwrap();
    assert!((carried[1] + carried[3] - (height - 46.0)).abs() < 1.0);
    // Nothing is drawn for a player without either.
    presentation.hud.hud_frame.namazu.effects.clear();
    presentation.hud.hud_frame.namazu.carried = Some(vec![None; 27].into());
    draw(&mut presentation, "namazu-hud-bare");
    assert_eq!(presentation.namazu().area(Element::Effects), None);
    assert_eq!(presentation.namazu().area(Element::Inventory), None);
}

#[test]
fn a_full_shulker_box_draws_all_its_cells() {
    let mut nodes = Vec::new();
    let mut next = 1;
    let mut presentation = presentation();
    let stack = |index: usize| PreviewStack {
        icon: None,
        count: index as u32 + 1,
        durability: (index == 4).then_some([20, 100]),
    };
    presentation.hud.hud_frame.namazu.shulker = Some(ShulkerPreview {
        color: "light_blue",
        slots: std::array::from_fn::<_, SHULKER_SLOTS, _>(|index| Some(stack(index))),
    });
    let metrics = presentation.text_metrics(SIZE, DpiScale::new(1.0).unwrap());
    let mut filled = 0;
    presentation.with_namazu(
        &mut nodes,
        &mut next,
        metrics,
        [960.0, 540.0],
        |_, facts, painter, _| {
            let shulker = facts.capture.shulker.as_ref().unwrap();
            filled = shulker.slots.iter().flatten().count();
            preview::draw(painter, shulker, [10.0, 10.0]);
        },
    );
    assert_eq!(filled, SHULKER_SLOTS);
    // Every cell draws its three layers, over the window's own frame.
    assert!(nodes.len() > SHULKER_SLOTS * 3);
}
