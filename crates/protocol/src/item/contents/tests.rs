use super::*;

/// Appends a named tag header in fixed little-endian NBT.
fn named(out: &mut Vec<u8>, tag: u8, name: &str) {
    out.push(tag);
    out.extend((name.len() as u16).to_le_bytes());
    out.extend(name.as_bytes());
}

fn string(out: &mut Vec<u8>, name: &str, value: &str) {
    named(out, TAG_STRING, name);
    out.extend((value.len() as u16).to_le_bytes());
    out.extend(value.as_bytes());
}

/// Item user data whose root `Items` list states `count` elements and holds `body`.
fn list(element: u8, count: i32, body: &[u8]) -> Vec<u8> {
    let mut extra = vec![0xff, 0xff, 1, TAG_COMPOUND, 0, 0];
    named(&mut extra, TAG_LIST, "Items");
    extra.push(element);
    extra.extend(count.to_le_bytes());
    extra.extend(body);
    extra.push(0);
    extra
}

fn items(entries: &[Vec<u8>]) -> Vec<u8> {
    list(TAG_COMPOUND, entries.len() as i32, &entries.concat())
}

/// A stored stack's compound body, end tag included.
fn item(name: &str, count: u8, damage: i16) -> Vec<u8> {
    let mut out = Vec::new();
    named(&mut out, TAG_BYTE, "Count");
    out.push(count);
    named(&mut out, TAG_SHORT, "Damage");
    out.extend(damage.to_le_bytes());
    string(&mut out, "Name", name);
    out.push(0);
    out
}

fn entry(identifier: &str, metadata: u32, count: u8) -> Option<ContainedItem> {
    Some(ContainedItem {
        identifier: identifier.into(),
        metadata,
        count,
        custom_name: None,
    })
}

#[test]
fn lists_five_entries_in_stored_order_and_counts_the_rest() {
    let entries: Vec<_> = (1..=27)
        .map(|count| item("minecraft:dirt", count, 0))
        .collect();
    let contents = item_contents(&items(&entries));
    let counts: Vec<_> = contents
        .listed
        .iter()
        .map(|item| item.as_ref().unwrap().count)
        .collect();
    assert_eq!(counts, [1, 2, 3, 4, 5]);
    assert_eq!(contents.unlisted, 22);
    assert_eq!(item_contents(&items(&entries[..5])).unlisted, 0);
}

#[test]
fn reads_a_stored_items_name_aux_and_custom_name() {
    let mut renamed = item("Diamond_Sword", 1, 3);
    renamed.pop();
    named(&mut renamed, TAG_COMPOUND, "tag");
    named(&mut renamed, TAG_COMPOUND, "display");
    string(&mut renamed, "Name", "§cBlade");
    renamed.extend([0, 0, 0]);
    let contents = item_contents(&items(&[
        renamed,
        item("example:gem", 200, -1),
        item("minecraft:potion", 1, ANY_AUX as i16),
    ]));
    assert_eq!(
        contents.listed,
        [
            Some(ContainedItem {
                custom_name: Some("§cBlade".into()),
                ..entry("minecraft:diamond_sword", 3, 1).unwrap()
            }),
            entry("example:gem", 0, 200),
            entry("minecraft:potion", 0, 1),
        ]
    );
}

#[test]
fn unreadable_entries_keep_their_place() {
    let mut nameless = Vec::new();
    named(&mut nameless, TAG_BYTE, "Count");
    nameless.extend([1, 0]);
    let contents = item_contents(&items(&[
        item("minecraft:dirt", 0, 0),
        nameless,
        vec![0],
        item("", 1, 0),
        item("minecraft:stone", 2, 0),
        item("minecraft:dirt", 0, 0),
    ]));
    assert_eq!(
        contents.listed,
        [None, None, None, None, entry("minecraft:stone", 0, 2)]
    );
    assert_eq!(contents.unlisted, 1);

    let bytes = item_contents(&list(TAG_BYTE, 6, &[7; 6]));
    assert_eq!(bytes.listed, vec![None; 5]);
    assert_eq!(bytes.unlisted, 1);
}

#[test]
fn absent_empty_and_malformed_lists_hold_nothing() {
    let one = item("minecraft:dirt", 1, 0);
    let mut truncated = items(&[one.clone(), one.clone()]);
    truncated.truncate(truncated.len() - 4);
    for extra in [
        Vec::new(),
        vec![1, 2, 3],
        vec![0xff, 0xff, 1, TAG_COMPOUND, 0, 0, 0],
        items(&[]),
        list(0, 0, &[]),
        list(0, i32::MAX, &[]),
        list(TAG_COMPOUND, -1, &[]),
        list(TAG_COMPOUND, i32::MAX, &one),
        truncated,
    ] {
        assert_eq!(
            item_contents(&extra),
            ContainedItems::default(),
            "{extra:?}"
        );
    }
}

/// Adds a slot, and optionally a tag with damage and an enchantment, to a stored stack.
fn slotted(name: &str, count: u8, slot: u8, damage: Option<i32>) -> Vec<u8> {
    let mut out = item(name, count, 0);
    out.pop();
    named(&mut out, TAG_BYTE, "Slot");
    out.push(slot);
    if let Some(damage) = damage {
        named(&mut out, TAG_COMPOUND, "tag");
        named(&mut out, TAG_INT, "Damage");
        out.extend(damage.to_le_bytes());
        named(&mut out, TAG_LIST, "ench");
        out.push(TAG_COMPOUND);
        out.extend(1i32.to_le_bytes());
        out.extend([0, 0]);
    }
    out.push(0);
    out
}

#[test]
fn a_full_shulker_keeps_every_stack_in_its_own_slot() {
    let entries: Vec<_> = (0..27)
        .map(|slot| slotted("minecraft:dirt", slot + 1, 26 - slot, None))
        .collect();
    let stored = stored_items(&items(&entries));
    assert_eq!(stored.len(), 27);
    for (index, stack) in stored.iter().enumerate() {
        assert_eq!(usize::from(stack.slot), 26 - index);
        assert_eq!(usize::from(stack.item.count), index + 1);
        assert!(!stack.enchanted);
        assert_eq!(stack.damage, 0);
    }
}

#[test]
fn a_stored_tool_keeps_its_damage_and_glint() {
    let stored = stored_items(&items(&[
        slotted("minecraft:diamond_sword", 1, 4, Some(100)),
        item("minecraft:stone", 3, 0),
        item("", 1, 0),
        slotted("minecraft:dirt", 1, 200, None),
    ]));
    assert_eq!(stored.len(), 2);
    assert_eq!((stored[0].slot, stored[0].damage), (4, 100));
    assert!(stored[0].enchanted);
    // An entry without a slot takes its place in the list.
    assert_eq!((stored[1].slot, stored[1].item.count), (1, 3));
}

#[test]
fn malformed_stored_lists_hold_nothing() {
    let one = slotted("minecraft:dirt", 1, 0, None);
    let mut truncated = items(&[one.clone(), one]);
    truncated.truncate(truncated.len() - 4);
    for extra in [
        Vec::new(),
        vec![1, 2, 3],
        truncated,
        list(TAG_BYTE, 6, &[7; 6]),
    ] {
        assert!(stored_items(&extra).is_empty(), "{extra:?}");
    }
}
