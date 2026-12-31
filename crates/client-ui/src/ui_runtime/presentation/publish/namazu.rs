//! What the Namazu HUD draws from the inventory: worn armor, totems and a hovered shulker box.

use super::{hovered_stack, item_icons::ItemResolver};
use assets::{
    block_entity_geometry::shulker_color_from_block_name, facts::TOTEM_IDENTIFIER,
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

/// Inventory facts of one HUD capture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NamazuCapture {
    /// Helmet, chestplate, leggings and boots.
    pub armor: [Option<WornItem>; 4],
    pub totems: u32,
    pub totem_icon: Option<IconRef>,
    pub shulker: Option<ShulkerPreview>,
}

/// Remaining and full durability after `damage`, for an item that wears out.
fn remaining(maximum: Option<u32>, damage: u32) -> Option<[u32; 2]> {
    maximum.map(|maximum| [maximum.saturating_sub(damage), maximum])
}

/// Resolves the capture against the same inventory snapshot as the vanilla HUD.
pub(super) fn capture(
    player_runtime: &player_state::PlayerState,
    items: &ItemResolver<'_>,
) -> NamazuCapture {
    let runtime = items.runtime;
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
        shulker: items
            .presentation
            .namazu()
            .config()
            .shulker_preview
            .then(|| shulker(player_runtime, items))
            .flatten(),
    }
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
