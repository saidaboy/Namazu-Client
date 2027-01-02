//! What the Namazu HUD draws from the game: worn armor, totems, the inventory, effects and a
//! hovered shulker box.

use super::{hovered_stack, item_icons::ItemResolver};
use assets::{
    HudTextureRole, block_entity_geometry::shulker_color_from_block_name, facts::TOTEM_IDENTIFIER,
    item::durability::builtin_item_durability,
};
use ui::IconRef;

/// Cells of a shulker box.
pub const SHULKER_SLOTS: usize = 27;

/// One worn piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WornItem {
    pub icon: Option<IconRef>,
    /// Remaining and full durability of an item that wears out.
    pub durability: Option<[u32; 2]>,
}

/// One stack shown in a contents preview.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewStack {
    pub icon: Option<IconRef>,
    pub count: u32,
    pub durability: Option<[u32; 2]>,
}

/// A shulker box's whole contents.
#[derive(Clone, Debug, PartialEq)]
pub struct ShulkerPreview {
    /// The box's dye name, such as `light_blue`; `undyed` for the plain one.
    pub color: &'static str,
    pub slots: [Option<PreviewStack>; SHULKER_SLOTS],
}

/// The first inventory slot above the hotbar's own, and how many follow.
const CARRIED_FIRST: u8 = 9;
const CARRIED_SLOTS: u8 = 27;

/// One active effect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectLine {
    pub name: String,
    /// Time left, `∞` for an endless effect.
    pub time: String,
    pub icon: Option<HudTextureRole>,
}

/// Facts of one HUD capture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NamazuCapture {
    /// Helmet, chestplate, leggings and boots.
    pub armor: [Option<WornItem>; 4],
    pub totems: u32,
    pub totem_icon: Option<IconRef>,
    pub shulker: Option<ShulkerPreview>,
    /// The inventory outside the hotbar, while the player shows it.
    pub carried: Option<Box<[Option<PreviewStack>]>>,
    /// Active effects, while the player lists them; they replace the vanilla icons.
    pub effects: Vec<EffectLine>,
}

/// Remaining and full durability after `damage`, for an item that wears out.
fn remaining(maximum: Option<u32>, damage: u32) -> Option<[u32; 2]> {
    maximum.map(|maximum| [maximum.saturating_sub(damage), maximum])
}

/// Resolves the capture against the same inventory snapshot as the vanilla HUD.
pub(super) fn capture(
    player_runtime: &player_state::PlayerState,
    items: &ItemResolver<'_>,
    now_millis: u64,
) -> NamazuCapture {
    let runtime = items.runtime;
    let config = items.presentation.namazu().config();
    let armor = runtime.local_armor(player_runtime);
    let worn = |stack: &protocol::NetworkItemStack| {
        let item = items.item(stack)?;
        item.identifier.as_ref()?;
        Some(WornItem {
            icon: items.icon(stack, None),
            durability: remaining(
                item.durability.maximum(),
                runtime
                    .stack_facts(stack)
                    .damage
                    .or(item.damage)
                    .unwrap_or(0),
            ),
        })
    };
    let ledger = runtime.inventory_ledger(player_runtime);
    let totems = (0..protocol::PLAYER_INVENTORY_SLOTS)
        .filter_map(|slot| ledger.displayed_stack(slot))
        .chain(runtime.local_offhand_stack(player_runtime))
        .filter(|stack| items.identifier(stack).as_deref() == Some(TOTEM_IDENTIFIER))
        .map(|stack| u32::from(stack.count))
        .sum();
    NamazuCapture {
        armor: [
            worn(&armor.helmet),
            worn(&armor.chestplate),
            worn(&armor.leggings),
            worn(&armor.boots),
        ],
        totems,
        totem_icon: items.presentation.item_icon(TOTEM_IDENTIFIER, 0),
        shulker: config
            .shulker_preview
            .then(|| shulker(player_runtime, items))
            .flatten(),
        carried: config.inventory.then(|| carried(player_runtime, items)),
        effects: if config.effects {
            effects(runtime, now_millis)
        } else {
            Vec::new()
        },
    }
}

/// The three rows above the hotbar's own.
fn carried(
    player_runtime: &player_state::PlayerState,
    items: &ItemResolver<'_>,
) -> Box<[Option<PreviewStack>]> {
    let runtime = items.runtime;
    let ledger = runtime.inventory_ledger(player_runtime);
    (CARRIED_FIRST..CARRIED_FIRST + CARRIED_SLOTS)
        .map(|slot| {
            let stack = ledger
                .displayed_stack(slot)
                .filter(|stack| stack.count > 0)?;
            let item = items.item(stack)?;
            Some(PreviewStack {
                icon: items.icon(stack, None),
                count: u32::from(stack.count),
                durability: remaining(
                    item.durability.maximum(),
                    runtime
                        .stack_facts(stack)
                        .damage
                        .or(item.damage)
                        .unwrap_or(0),
                ),
            })
        })
        .collect()
}

/// Active effects in effect ID order, named in the player's language.
fn effects(runtime: &crate::ui_runtime::UiRuntime, now_millis: u64) -> Vec<EffectLine> {
    let mut active = runtime.mob_effect_entries(now_millis);
    active.retain(|effect| effect.remaining_ticks != Some(0));
    active.sort_by_key(|effect| effect.effect_id);
    active
        .into_iter()
        .filter_map(|effect| {
            let descriptor = assets::effect_descriptor(effect.effect_id)?;
            let mut name = runtime
                .translation(descriptor.name_key)
                .map_or_else(|| descriptor.identifier.to_owned(), |name| name.to_string());
            if effect.amplifier > 0 {
                name.push(' ');
                name.push_str(&roman(effect.amplifier.saturating_add(1)));
            }
            Some(EffectLine {
                name,
                time: effect
                    .remaining_ticks
                    .map_or_else(|| "∞".to_owned(), time_left),
                icon: descriptor.icon,
            })
        })
        .collect()
}

/// Ticks as `MM:SS`, counting whole seconds down.
pub fn time_left(ticks: u64) -> String {
    let seconds = ticks.div_ceil(20);
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// A level as a Roman numeral.
pub fn roman(mut level: i32) -> String {
    const NUMERALS: [(i32, &str); 9] = [
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut text = String::new();
    for (value, numeral) in NUMERALS {
        while level >= value {
            text.push_str(numeral);
            level -= value;
        }
    }
    text
}

/// The hovered shulker box, else one carried on the pointer, as a finger's tap leaves it.
fn shulker(
    player_runtime: &player_state::PlayerState,
    items: &ItemResolver<'_>,
) -> Option<ShulkerPreview> {
    let runtime = items.runtime;
    if !runtime.inventory_open() {
        return None;
    }
    let preview = |stack: &protocol::NetworkItemStack| {
        let color = shulker_color_from_block_name(&items.identifier(stack)?)?;
        contents(items, runtime.stack_facts(stack).stored_items(), color)
    };
    hovered_stack(player_runtime, runtime)
        .and_then(|(stack, _)| preview(&stack))
        .or_else(|| {
            runtime
                .inventory_ledger(player_runtime)
                .cursor_stack()
                .and_then(preview)
        })
}

/// Resolves every stored stack's art; an empty box has no preview.
fn contents(
    items: &ItemResolver<'_>,
    stored: &[protocol::StoredItem],
    color: &'static str,
) -> Option<ShulkerPreview> {
    let mut slots = [None; SHULKER_SLOTS];
    for stored in stored {
        let Some(cell) = slots.get_mut(usize::from(stored.slot)) else {
            continue;
        };
        let identifier = assets::item::retail::canonical_identifier(&stored.item.identifier)
            .unwrap_or(&stored.item.identifier);
        *cell = Some(PreviewStack {
            icon: items
                .presentation
                .item_icon(identifier, stored.item.metadata)
                .map(|icon| icon.with_glint(stored.enchanted)),
            count: u32::from(stored.item.count),
            durability: remaining(builtin_item_durability(identifier).maximum(), stored.damage),
        });
    }
    slots
        .iter()
        .any(Option::is_some)
        .then_some(ShulkerPreview { color, slots })
}
