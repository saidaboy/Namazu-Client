//! Java combat: how charged the next attack is, for the gauge and the lowered hand.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::Real;
use client_presentation::camera::{CameraSettingsAuthority, FirstPersonHandMotion};
use client_shell::ui_resources::{UiPresentationResource, UiRuntimeResource, update};
use client_state::{PlayerRuntime, SemanticInputSnapshot};
use gameplay::melee::Crosshair;
use semantic_input::Action;
use session_world::ClientWorld;

use crate::melee::MeleeTarget;

/// How fast Java moves the hand towards its height, per second.
const HAND_SPEED: f32 = 8.0;
/// The gauge's steps, so an unchanged picture is not drawn again.
const GAUGE_STEPS: f32 = 28.0;

/// Java's attacks each second with an item; the bare hand's 4 covers everything else.
pub(super) fn attack_speed(identifier: Option<&str>) -> f32 {
    let Some(name) = identifier else { return 4.0 };
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    match name {
        "trident" => return 1.1,
        "mace" => return 0.6,
        _ => {}
    }
    let Some((material, tool)) = name.rsplit_once('_') else {
        return 4.0;
    };
    match (tool, material) {
        ("sword", _) => 1.6,
        ("pickaxe", _) => 1.2,
        ("shovel", _) => 1.0,
        ("axe", "wooden" | "stone" | "copper") => 0.8,
        ("axe", "iron") => 0.9,
        ("axe", _) => 1.0,
        ("hoe", "wooden" | "golden") => 1.0,
        ("hoe", "stone" | "copper") => 2.0,
        ("hoe", "iron") => 3.0,
        _ => 4.0,
    }
}

/// Time since the attack that emptied the charge, and the hand height that follows it.
pub(super) struct AttackCharge {
    item: Option<Box<str>>,
    since: Duration,
    height: f32,
}

impl Default for AttackCharge {
    fn default() -> Self {
        Self {
            item: None,
            since: Duration::from_secs(60),
            height: 1.0,
        }
    }
}

impl AttackCharge {
    /// Advances one frame and returns the charge, 0 to 1.
    pub(super) fn advance(&mut self, delta: Duration, item: Option<&str>, attacked: bool) -> f32 {
        if attacked || self.item.as_deref() != item {
            self.since = Duration::ZERO;
            self.item = item.map(Into::into);
        } else {
            self.since = self.since.saturating_add(delta);
        }
        let charge = (self.since.as_secs_f32() * attack_speed(item)).min(1.0);
        let step = HAND_SPEED * delta.as_secs_f32();
        self.height += (charge.powi(3) - self.height).clamp(-step, step);
        charge
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "The Bevy system reads the swing, item and target separately."
)]
pub(super) fn drive_combat(
    time: Res<Time<Real>>,
    input: Res<SemanticInputSnapshot>,
    target: Option<Res<MeleeTarget>>,
    player: Res<PlayerRuntime>,
    ui: Res<UiRuntimeResource>,
    world: Option<Res<ClientWorld>>,
    settings: Option<ResMut<CameraSettingsAuthority>>,
    hand: Option<ResMut<FirstPersonHandMotion>>,
    mut presentation: ResMut<UiPresentationResource>,
    mut state: Local<AttackCharge>,
) {
    let enabled = presentation.namazu().config().java_combat;
    if let Some(mut settings) = settings
        && settings.java_combat() != enabled
    {
        settings.set_java_combat(enabled);
    }
    let authority = world
        .as_deref()
        .and_then(|world| world.stream())
        .map(|stream| stream.authority())
        .filter(|_| enabled);
    let (charge, dip) = if let Some(authority) = authority {
        let item = player
            .selected_backing_stack()
            .and_then(|stack| authority.stack_identifier(stack));
        // Mining a block swings without spending the charge.
        let mines = target.is_some_and(|target| matches!(target.crosshair, Some(Crosshair::Block)));
        let attacked = super::presses(&input, Action::Attack) > 0 && !mines;
        let charge = state.advance(time.delta(), item.as_deref(), attacked);
        // One motion moves both hands, and Java keeps a held off-hand item up.
        let dips = ui
            .local_offhand_stack(&player)
            .is_none_or(|stack| stack.count == 0);
        (
            Some((charge * GAUGE_STEPS).floor() / GAUGE_STEPS),
            if dips { 1.0 - state.height } else { 0.0 },
        )
    } else {
        *state = AttackCharge::default();
        (None, 0.0)
    };
    if let Some(mut hand) = hand
        && hand.attack_dip != dip
    {
        hand.attack_dip = dip;
    }
    update(&mut presentation, |view| {
        view.namazu_mut().set_attack_charge(charge)
    });
}
