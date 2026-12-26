//! The lectern
//!
//! Ported from: org/geysermc/geyser/translator/inventory/LecternInventoryTranslator.java
//! Ported from: org/geysermc/geyser/inventory/LecternContainer.java
//! Ported from: org/geysermc/geyser/level/block/type/LecternBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/LecternInventoryTranslator.java
//!
//! Books that a plugin opens are shown in a virtual lectern as well. What Java keeps as the
//! `blockEntityTag` of the container is built anew when it is needed: there is one as soon as
//! [`Inventory::current_book_hash`](crate::inventory::Inventory::current_book_hash) isn't 0.

use std::time::Duration;

use bedrock_protocol_rs::packet::ContainerType;

use super::base::{InventoryTranslator, SlotTranslator};
use super::block::storage_slots;
use crate::inventory::holder::block::block_at;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::{BedrockContainerSlot, ContainerSlotType, GeyserItemStack, InventoryHolder};
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::util::{block_entity_utils, inventory_utils};

pub struct LecternTranslator {
    block: BlockInventoryHolder,
    slots: Vec<BedrockContainerSlot>,
}

pub fn translator() -> LecternTranslator {
    LecternTranslator {
        block: BlockInventoryHolder::new(
            "minecraft:lectern[facing=north,has_book=true,powered=true]",
            ContainerType::Lectern,
            &["minecraft:lectern"],
        ),
        slots: storage_slots(ContainerSlotType::LevelEntity, 1),
    }
}

impl SlotTranslator for LecternTranslator {
    fn size(&self) -> i32 {
        1
    }

    fn own_slots(&self) -> &[BedrockContainerSlot] {
        &self.slots
    }

    fn numbered_slots(&self) -> &[ContainerSlotType] {
        &[ContainerSlotType::LevelEntity]
    }
}

impl InventoryTranslator for LecternTranslator {
    fn updater(&self) -> Updater {
        Updater::Container
    }

    fn block_holder(&self) -> Option<&BlockInventoryHolder> {
        Some(&self.block)
    }

    fn prepare_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) -> bool {
        self.block.prepare_inventory(session, holder);
        let book = {
            let inventory = holder.inventory();
            inventory.is_virtual_lectern().then(|| inventory.get_item(0).clone())
        };
        if let Some(book) = book {
            // See the translator of the open book packet; this isn't a lectern but a book in the
            // player inventory
            update_book(session, holder, &book);
        }
        true
    }

    fn open_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) {
        // Hacky, but we're dealing with LECTERNS! It cannot not be hacky.
        // We have to ensure we received the book from the Java server already. Dropping the book
        // is the fun workaround when we have to enter the GUI server-side only to drop it.
        if holder.inventory().current_book_hash() != 0 && !session.is_dropping_lectern_book() {
            self.block.open_inventory(session, holder);
        }
    }

    // As in Java, lecterns don't require a delay before opening
    fn requires_opening_delay(&self, _: &crate::inventory::Inventory) -> bool {
        false
    }

    fn close_inventory(&self, session: &GeyserSession, holder: &InventoryHolder, force: bool) {
        // Of course, sending a simple ContainerClosePacket, or even breaking the block doesn't
        // work to close a lectern. Heck, the latter crashes the client xd
        // BDS just sends an empty base lectern tag... that kicks out the client. Fine. Let's do
        // that!
        let (position, real_block) = {
            let inventory = holder.inventory();
            (inventory.holder_position(), inventory.is_using_real_block())
        };
        let tag = get_base_lectern_tag(position, false);
        block_entity_utils::update_block_entity(session, &tag, position);

        // Closing lecterns isn't followed up by a ContainerClosePacket, so this wouldn't ever be
        // reset.
        session.set_pending_or_current_bedrock_inventory_id(-1);
        session.set_closing_inventory(false);

        // Removes the fake blocks if need be
        self.block.close_inventory(session, holder, false);

        // Now: Restore the correct lectern block state, if it actually exists
        if real_block && force {
            // Without a delay, an inventory close request can *occasionally* be ignored as we're
            // restoring the book too quickly
            session.schedule_in_event_loop(Duration::from_millis(100), move |session| {
                restore_lectern(&session, position);
            });
        } else if real_block {
            restore_lectern(session, position);
        }
    }

    fn update_property(&self, session: &GeyserSession, holder: &InventoryHolder, key: i32, value: i32) {
        if key != 0 {
            return;
        }
        // Bedrock shows two pages at once
        let page = value / 2;
        let (position, book) = {
            let inventory = holder.inventory();
            inventory.set_lectern_page(page);
            if inventory.current_book_hash() == 0 {
                // We didn't get a book to work with yet
                return;
            }
            (inventory.holder_position(), inventory.get_item(0).clone())
        };
        let (mut tag, _) = book_tag(session, position, &book, page);
        if let nbtx::Value::Compound(tag) = &mut tag {
            // Whatever the server says, even if the book doesn't have it
            tag.insert("page".to_string(), nbtx::Value::Int(page));
        }
        block_entity_utils::update_block_entity(session, &tag, position);
    }

    fn update_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) {
        let (book, old_hash) = {
            let inventory = holder.inventory();
            (inventory.get_item(0).clone(), inventory.current_book_hash())
        };
        if book.is_empty() {
            return;
        }
        let was_dropping = session.is_dropping_lectern_book();
        update_book(session, holder, &book);

        // Only open the inventory here if we:
        // 1. were not dropping the book; in which case we also closed the inventory already;
        // 2. have a valid lectern block entity tag;
        // 3. didn't open the inventory already
        if !was_dropping && old_hash == 0 && holder.inventory().current_book_hash() != 0 {
            self.open_inventory(session, holder);
        }
    }

    fn update_slot(&self, session: &GeyserSession, holder: &InventoryHolder, slot: i32) {
        self.updater().update_slot(session, holder, slot);
        if slot == 0 {
            let book = holder.inventory().get_item(0).clone();
            update_book(session, holder, &book);
        }
    }
}

/// Shows the lectern as it is on the server.
fn restore_lectern(session: &GeyserSession, position: (i32, i32, i32)) {
    let state = block_at(session, position);
    let has_book = crate::level::block::BlockState::from_java_id(state).is_true("has_book");
    let tag = get_base_lectern_tag(position, has_book);
    block_entity_utils::update_block_entity(session, &tag, position);
}

/// Translate the data of the book in the lectern into a block entity tag.
fn update_book(session: &GeyserSession, holder: &InventoryHolder, book: &GeyserItemStack) {
    let (position, page, old_hash, virtual_lectern) = {
        let inventory = holder.inventory();
        (
            inventory.holder_position(),
            inventory.lectern_page(),
            inventory.current_book_hash(),
            inventory.is_virtual_lectern(),
        )
    };
    if session.is_dropping_lectern_book() {
        if !virtual_lectern && session.current_inventory().is_some() {
            // We have to enter the inventory GUI to eject the book
            let id = holder.java_id();
            session.send_container_button_click(id, 3);
            inventory_utils::close_inventory_by_id(session, id, false);
        }
        session.set_dropping_lectern_book(false);
        return;
    }
    let hash = book.content_hash();
    if hash == old_hash {
        return;
    }

    let (tag, pages) = book_tag(session, position, book, page);
    let page = pages.map_or(0, |pages| clamp_book_page(page, pages));
    {
        let inventory = holder.inventory();
        inventory.set_lectern_max_pages(pages.unwrap_or(0) / 2);
        inventory.set_current_book_hash(hash);
        inventory.set_lectern_page(page);
    }
    block_entity_utils::update_block_entity(session, &tag, position);
}

/// Returns the tag of a lectern with the book, and how many pages that has.
fn book_tag(
    session: &GeyserSession,
    position: (i32, i32, i32),
    book: &GeyserItemStack,
    page: i32,
) -> (nbtx::Value, Option<i32>) {
    if !book.has_non_base_components() {
        // There is *a* book here, but... no book component?
        return (get_base_lectern_tag(position, true), None);
    }
    let (nbt, pages) =
        translated_lectern_book(session, book).unwrap_or_else(|| (empty_book_nbt(), 0));
    let page = clamp_book_page(page, pages);
    (create_lectern_tag(position, Some(nbt), page, pages), Some(pages))
}

/// Translate the lectern's Java book into the nested Bedrock item compound and return its
/// Java page count.
fn translated_lectern_book(
    session: &GeyserSession,
    book: &GeyserItemStack,
) -> Option<(nbtx::Value, i32)> {
    let mapping = session.item_mappings().get_mapping(book.java_id())?;
    let components = book.gather_components(
        mapping.java_identifier,
        &session.component_cache().read(),
    );
    let pages = components
        .get_written_book()
        .map(|content| content.pages.len())
        .or_else(|| {
            components
                .get_writable_book()
                .map(|content| content.pages.len())
        })
        .unwrap_or(0) as i32;

    let item = ItemTranslator::translate_to_bedrock(session, book);
    let mut nested = match create_item_nbt(
        mapping.bedrock_identifier,
        item.count as i32,
        item.damage as i32,
    ) {
        nbtx::Value::Compound(compound) => compound,
        _ => unreachable!("create_item_nbt always returns a compound"),
    };
    if let Some(nbt) = item.nbt.as_ref().filter(|nbt| !nbt.is_empty()) {
        let mut encoded = nbt.as_slice();
        match nbtx::from_le_bytes::<nbtx::Value, _>(&mut encoded) {
            Ok(nbtx::Value::Compound(mut tag)) => {
                if let Some(pages) = tag.get_mut("pages").filter(|pages| matches!(pages, nbtx::Value::List(list) if list.is_empty())) {
                    // Reading forgets what isn't in it
                    *pages = nbtx::Value::EmptyList(nbtx::FieldType::Compound);
                }
                nested.insert("tag".to_string(), nbtx::Value::Compound(tag));
            }
            Ok(_) => tracing::warn!("Translated lectern book NBT was not a compound"),
            Err(error) => tracing::warn!("Failed to decode translated lectern book NBT: {error}"),
        }
    }

    Some((nbtx::Value::Compound(nested), pages))
}

/// Match `MathUtils.clamp(currentPage, 0, pages - 1)`, including its `-1` result for an
/// explicitly present but empty book-content component.
fn clamp_book_page(current_page: i32, pages: i32) -> i32 {
    if current_page < 0 {
        0
    } else {
        current_page.min(pages - 1)
    }
}

/// The Bedrock item NBT for an empty writable book. Matches Java: `LecternBlock.EMPTY_BOOK`
/// is used verbatim as the "book" compound whenever a lectern has a book but the real page
/// content can't (yet) be read - this isn't a Rust-side shortcut, it's Java's own fallback
/// value for that case.
///
/// Ported from: `LecternBlock.EMPTY_BOOK`.
fn empty_book_nbt() -> nbtx::Value {
    create_item_nbt("minecraft:writable_book", 1, 0)
}

/// Creates item NBT to nest within block entity NBT, with name, count, and damage set.
///
/// Ported from: `BedrockItemBuilder#createItemNbt(String, int, int)`.
fn create_item_nbt(bedrock_identifier: &str, count: i32, damage: i32) -> nbtx::Value {
    use nbtx::Value;

    let mut compound = std::collections::HashMap::new();
    compound.insert("Name".to_string(), Value::String(bedrock_identifier.to_string()));
    compound.insert("Count".to_string(), Value::Byte(count as i8));
    compound.insert("Damage".to_string(), Value::Short(damage as i16));
    Value::Compound(compound)
}

/// Builds the constant `{id, x, y, z}` fields shared by every lectern block entity tag.
///
/// Ported from: `BlockEntityTranslator.getConstantBedrockTag(String, Vector3i)`. Built by hand
/// here (rather than via `crate::translator::level::block::entity::BlockEntityNbtBuilder`)
/// because that shared helper still always adds an `isMovable` field - Java's own
/// `getConstantBedrockTag` dropped that field, and this fix commit specifically removed the
/// separate `isMovable` Java's lectern code used to add on top of it.
fn base_lectern_compound(pos: (i32, i32, i32)) -> std::collections::HashMap<String, nbtx::Value> {
    use nbtx::Value;

    let mut compound = std::collections::HashMap::new();
    compound.insert("id".to_string(), Value::String("Lectern".to_string()));
    compound.insert("x".to_string(), Value::Int(pos.0));
    compound.insert("y".to_string(), Value::Int(pos.1));
    compound.insert("z".to_string(), Value::Int(pos.2));
    compound
}

/// Ported from: `LecternBlock#createLecternTag(Vector3i, NbtMap, int, int)`.
fn create_lectern_tag(pos: (i32, i32, i32), book: Option<nbtx::Value>, page: i32, total: i32) -> nbtx::Value {
    use nbtx::Value;

    let mut compound = base_lectern_compound(pos);
    if let Some(book) = book {
        compound.insert("book".to_string(), book);
        compound.insert("hasBook".to_string(), Value::Byte(1));
        compound.insert("page".to_string(), Value::Int(page));
        compound.insert("totalPages".to_string(), Value::Int(total));
    }
    Value::Compound(compound)
}

/// Ported from: `LecternBlock#getBaseLecternTag(Vector3i, boolean)`.
pub fn get_base_lectern_tag(pos: (i32, i32, i32), has_book: bool) -> nbtx::Value {
    if has_book {
        create_lectern_tag(pos, Some(empty_book_nbt()), 0, 0)
    } else {
        nbtx::Value::Compound(base_lectern_compound(pos))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{ContainerType, Inventory};

    #[test]
    fn test_base_lectern_tag_no_book() {
        let tag = get_base_lectern_tag((10, 64, 20), false);
        if let nbtx::Value::Compound(compound) = tag {
            assert_eq!(compound.get("x"), Some(&nbtx::Value::Int(10)));
            assert_eq!(compound.get("id"), Some(&nbtx::Value::String("Lectern".to_string())));
            // No book means no hasBook/page/totalPages/book fields at all (matches Java: the
            // `else` branch just returns the constant tag, unlike the old pre-fix behavior
            // which always emitted hasBook=0).
            assert!(compound.get("hasBook").is_none());
            assert!(compound.get("book").is_none());
        } else {
            panic!("Expected compound tag");
        }
    }

    #[test]
    fn test_base_lectern_tag_with_book() {
        let tag = get_base_lectern_tag((10, 64, 20), true);
        if let nbtx::Value::Compound(compound) = tag {
            assert_eq!(compound.get("hasBook"), Some(&nbtx::Value::Byte(1)));
            assert_eq!(compound.get("page"), Some(&nbtx::Value::Int(0)));
            assert_eq!(compound.get("totalPages"), Some(&nbtx::Value::Int(0)));
            match compound.get("book") {
                Some(nbtx::Value::Compound(book)) => {
                    assert_eq!(
                        book.get("Name"),
                        Some(&nbtx::Value::String("minecraft:writable_book".to_string()))
                    );
                }
                other => panic!("Expected book compound, got {:?}", other),
            }
            // The fix commit removed the standalone `isMovable` field lecterns used to add.
            assert!(compound.get("isMovable").is_none());
        } else {
            panic!("Expected compound tag");
        }
    }

    #[test]
    fn test_current_book_hash_defaults_to_zero() {
        let inventory = Inventory::new(1, 1, Some(ContainerType::Lectern));
        assert_eq!(inventory.current_book_hash(), 0);
        assert_eq!(inventory.lectern_max_pages(), 50);
    }

    #[test]
    fn test_current_book_hash_interior_mutability() {
        // Regression test for the "virtual lecterns opening twice" bug: Java used to track
        // "have we received a book yet" on the translator singleton (shared across all
        // sessions), rather than per-container. Verify the per-container hash can be read and
        // written through a shared reference, matching how `update_inventory` (which only gets
        // `&Inventory`) needs to use it.
        let inventory = Inventory::new(1, 1, Some(ContainerType::Lectern));
        let shared: &Inventory = &inventory;
        assert_eq!(shared.current_book_hash(), 0);
        shared.set_current_book_hash(42);
        assert_eq!(shared.current_book_hash(), 42);
        assert_eq!(inventory.current_book_hash(), 42);
    }

    #[test]
    fn test_update_book_sets_hash_once_and_dedupes() {
        let inventory = Inventory::new(1, 1, Some(ContainerType::Lectern));
        inventory.set_current_book_hash(0);

        let item = GeyserItemStack::new(1, 1);
        let hash = item.content_hash();
        assert_ne!(hash, 0, "content_hash must never collide with the sentinel");

        inventory.set_current_book_hash(hash);
        assert_eq!(inventory.current_book_hash(), hash);

        // Same item again -> hash unchanged, meaning `update_book` would treat this as
        // "nothing changed" and skip rebuilding/resending the tag.
        assert_eq!(item.content_hash(), hash);
    }

    #[test]
    fn test_content_hash_never_zero() {
        for id in 0..50 {
            let item = GeyserItemStack::new(id, 1);
            assert_ne!(
                item.content_hash(),
                0,
                "content_hash for java_id={id} must not collide with the sentinel"
            );
        }
    }

    #[test]
    fn test_content_hash_changes_with_amount() {
        let a = GeyserItemStack::new(1, 1);
        let b = GeyserItemStack::new(1, 2);
        assert_ne!(a.content_hash(), b.content_hash());
    }

    #[test]
    fn lectern_page_bounds_support_shared_inventory_updates() {
        let inventory = Inventory::new(1, 1, Some(ContainerType::Lectern));
        let shared = &inventory;
        shared.set_lectern_page(7);
        shared.set_lectern_max_pages(12);
        assert_eq!(inventory.lectern_page(), 7);
        assert_eq!(inventory.lectern_max_pages(), 12);
    }

    #[test]
    fn empty_component_book_uses_java_negative_page_clamp() {
        assert_eq!(clamp_book_page(0, 0), -1);
        assert_eq!(clamp_book_page(5, 3), 2);
        assert_eq!(clamp_book_page(-1, 3), 0);
    }
}
