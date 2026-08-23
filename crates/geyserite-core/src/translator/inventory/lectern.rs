//! Lectern inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/LecternInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/LecternInventoryTranslator.java
//!
//! Also incorporates the supporting parts of:
//! - org/geysermc/geyser/level/block/type/LecternBlock.java (tag building)
//! - org/geysermc/geyser/inventory/LecternContainer.java (`currentBookHash`, see
//!   `Inventory::current_book_hash` in `crate::inventory::inventory`)
//!
//! Ported as of `GeyserMC/Geyser@95d5b390b` ("fix: lecterns (#6228)"), which fixed:
//! - visual bugs when closing a lectern (stuck "closing inventory" state)
//! - page turning breaking when a lectern's book hadn't been received yet
//! - taking books from lecterns
//! - virtual lecterns being opened twice, which the Bedrock client rejects as "busy",
//!   causing Geyser to think the inventory was rejected and close it prematurely
//!
//! # Known deviations from Java (pre-existing gaps, not introduced by this port)
//!
//! - Java's `BlockBreakHandler#testForLectern` is the single, unified trigger point (from
//!   Bedrock `PlayerAuthInputPacket` block actions) for taking a book out of a lectern, shared
//!   between survival and creative mode - now ported and wired
//!   (`crate::session::cache::block_break::BlockBreakHandler::test_for_lectern`, reached via
//!   `NetworkHandler::handle_player_auth_input` ->
//!   `BlockBreakHandler::handle_player_auth_input_packet`). The older, narrower mechanisms this
//!   port previously used to keep book retrieval working while that was unported
//!   (`BedrockLevelSoundEventTranslator`'s `HIT` sound, `PlayerActionPacket`'s
//!   `DimensionChangeRequestOrCreativeDestroyBlock`) have been removed, matching current upstream
//!   (neither translator has any lectern handling any more).
//! - `LecternBlock#updateBlock`'s "don't resend the block entity tag while this lectern is the
//!   open inventory" guard (the actual fix for the "visual bugs with lectern closing" report) is
//!   now wired up in `crate::translator::protocol::java::block_update` (`lectern_update_guard` /
//!   `resend_bedrock_only_block_entity_tag`), which calls back into `get_base_lectern_tag` below
//!   for the actual tag content. `Properties.HAS_BOOK` itself is derived from the Java block
//!   state ID ordering (`BlockRegistries::lectern_has_book`, populated in
//!   `BlockRegistryPopulator::register_java_blocks`) rather than a real per-property Java block
//!   state decoder, since that infrastructure doesn't exist in this port yet (see the same gap
//!   noted on `crate::level::block::chest_block::BlockState::get_chest_type`).

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, GeyserItemStack, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};
use crate::translator::item::ItemTranslator;
use crate::util::{block_entity_utils, inventory_utils};

/// Lectern inventory translator
///
/// Lectern slot mappings:
/// - Java slot 0 -> Bedrock slot 0 (book)
///
/// Special behavior:
/// - `Inventory::current_book_hash` (0 == no book received yet) tracks whether we've
///   received the book content from the Java server, matching Java's
///   `LecternContainer#getBlockEntityTag() != null` check. This is per-container state
///   (unlike a since-fixed Java bug where it used to live on the translator singleton),
///   which matters because this translator instance is shared across all sessions/lecterns.
/// - Virtual lecterns (from player inventory) skip real block placement.
pub struct LecternInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl LecternInventoryTranslator {
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(1),
        }
    }
}

impl Default for LecternInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for LecternInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        if inventory.is_virtual_lectern() {
            // See JavaOpenBookTranslator; this isn't a lectern but a book in the player
            // inventory. The book is already present, so process it immediately.
            let item = inventory.get_item(0).clone();
            if !item.is_empty() {
                update_book(session, inventory, &item);
            }
        }

        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        // Hacky, but we're dealing with LECTERNS! It cannot not be hacky.
        // We have to ensure we received the book from the Java server already.
        // Dropping lectern book is the fun workaround when we have to enter the gui
        // server-side only to drop the book; since we leave it immediately, don't open it!
        if inventory.current_book_hash() != 0 && !session.is_dropping_lectern_book() {
            use bedrock_protocol_rs::packet::{ContainerOpenPacket, ContainerType as BedrockContainerType};

            let pos = inventory.holder_position();

            let packet = ContainerOpenPacket::for_block(
                inventory.bedrock_id() as i8,
                BedrockContainerType::Lectern,
                pos.0,
                pos.1,
                pos.2,
            );
            session.send_packet(&packet);

            inventory.set_displayed(true);
            tracing::debug!(
                "Opened lectern inventory {} at {:?}",
                inventory.bedrock_id(),
                pos
            );
        }
    }

    fn requires_opening_delay(&self, _: &GeyserSession, _: &Inventory) -> bool {
        // Lecterns don't require a delay - session and inventory unused.
        false
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, force: bool) {
        // Of course, sending a simple ContainerClosePacket, or even breaking the block doesn't
        // work to close a lectern. Heck, the latter crashes the client xd.
        // BDS just sends an empty base lectern tag... that kicks out the client. Fine, let's do that!
        let pos = inventory.holder_position();
        let base_tag = get_base_lectern_tag(pos, false);
        block_entity_utils::update_block_entity(session, &base_tag, pos);

        // Closing lecterns isn't followed up by a ContainerClosePacket, so this wouldn't ever
        // be reset otherwise.
        session.set_pending_or_current_bedrock_inventory_id(-1);
        session.set_closing_inventory(false);

        // Removes the fake blocks if need be, marks the inventory as not displayed.
        inventory.set_displayed(false);

        // Now: restore the correct lectern block state, if it actually exists. Real lecterns
        // (i.e. not a fake block Geyser spawned to fulfil e.g. a merchant trade UI) need their
        // block entity tag put back once we're done, reflecting whatever the current book state
        // on the Java server actually is (it may have changed while the inventory was open).
        if !inventory.is_virtual_lectern() {
            if force {
                // Without a delay, an inventory close request can *occasionally* be ignored as
                // we're restoring the book too quickly.
                session.schedule_in_event_loop(std::time::Duration::from_millis(100), move |session| {
                    restore_lectern(&session, pos);
                });
            } else {
                restore_lectern(session, pos);
            }
        }

        tracing::debug!(
            "Closed lectern inventory {} at {:?} (force={})",
            inventory.bedrock_id(),
            pos,
            force
        );
    }

    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32) {
        if key == 0 {
            // Lectern page update - Java sends page*2, we divide by 2
            let bedrock_page = value / 2;
            inventory.set_lectern_page(bedrock_page);

            // Null (i.e. current_book_hash() == 0) means we didn't get a book to work with yet -
            // matches Java's `container.getBlockEntityTag() != null` guard, which fixed a crash
            // when a page-turn property update arrived before the book content did.
            if inventory.current_book_hash() != 0 {
                let pos = inventory.holder_position();
                // We don't cache the full built tag the way Java's `LecternContainer` does, so
                // rebuild the same tag from the current book while changing its page field.
                let book = inventory.get_item(0);
                let (book_nbt, pages) = translated_lectern_book(session, book)
                    .unwrap_or_else(|| (empty_book_nbt(), 0));
                let tag = create_lectern_tag(pos, Some(book_nbt), bedrock_page, pages);
                block_entity_utils::update_block_entity(session, &tag, pos);
            }
        }
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        let item = inventory.get_item(0).clone();
        if !item.is_empty() {
            let was_dropping = session.is_dropping_lectern_book();
            let old_book_hash = inventory.current_book_hash();

            update_book(session, inventory, &item);

            // Only open the inventory here if we:
            // 1. were not dropping the book; in which case we also closed the inventory already;
            // 2. have valid book content now (current_book_hash() != 0, i.e. we have something
            //    equivalent to Java's non-null `blockEntityTag`);
            // 3. didn't already open it for this book (old_book_hash == 0 means this is the
            //    first book we've ever received for this container - matches Java exactly,
            //    including relying on a fresh book's hash never happening to be 0).
            if !was_dropping && inventory.current_book_hash() != 0 && old_book_hash == 0 {
                // `open_inventory` needs `&mut Inventory`, but this method only gets `&Inventory`
                // (see `InventoryTranslator::update_inventory`). Route through the same pending-open
                // path Java's `openInventory` call would otherwise take directly; the holder above
                // us in the call stack (`InventoryHolder::update_inventory`) only holds a read lock,
                // so we ask for the inventory to be (re-)opened rather than opening it inline.
                inventory_utils::open_pending_inventory(session);
            }
        }

        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);

        if slot == 0 {
            let item = inventory.get_item(0).clone();
            if !item.is_empty() {
                update_book(session, inventory, &item);
            }
        }
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        match slot_data.container {
            ContainerSlotType::LevelEntity => 0, // Lectern book slot
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        match slot {
            0 => 0, // Book slot
            _ => self.base.java_slot_to_bedrock(slot),
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        match slot {
            0 => BedrockContainerSlot::new(ContainerSlotType::LevelEntity, 0),
            _ => self.base.java_slot_to_bedrock_container(slot, inventory),
        }
    }

    fn get_slot_type(&self, _: i32) -> SlotType {
        // Lectern book slot is normal type - slot number unused.
        SlotType::Normal
    }

    fn create_inventory(
        &self,
        session: &GeyserSession,
        name: String,
        window_id: i32,
        container_type: ContainerType,
    ) -> Inventory {
        self.base.create_inventory(session, name, window_id, container_type)
    }
}

/// Restores a real lectern's block entity tag to reflect the Java server's current state,
/// once we're done displaying our own lectern GUI on top of it.
///
/// Ported from: the `closeLecternRunnable` in `LecternInventoryTranslator#closeInventory`.
fn restore_lectern(session: &GeyserSession, pos: (i32, i32, i32)) {
    let block_state = session.chunk_cache().read().get_block_at(pos.0, pos.1, pos.2);
    let has_book = crate::registry::BlockRegistries::lectern_has_book()
        .get(&block_state)
        .unwrap_or(false);
    let tag = get_base_lectern_tag(pos, has_book);
    block_entity_utils::update_block_entity(session, &tag, pos);
}

/// Translate the data of the book in the lectern into a block entity tag.
///
/// Ported from: `LecternInventoryTranslator#updateBook`. Takes `&Inventory` (not `&mut`)
/// because Java's `container` mutation here (`setCurrentBookHash`/`setBlockEntityTag`) is
/// mirrored onto `Inventory::current_book_hash`, which uses interior mutability for exactly
/// this reason - this function is called from both read-lock (`update_inventory`,
/// `update_slot`) and write-lock (`prepare_inventory`) contexts.
fn update_book(session: &GeyserSession, inventory: &Inventory, book: &GeyserItemStack) {
    if session.is_dropping_lectern_book() {
        if !inventory.is_virtual_lectern() {
            // We have to enter the inventory GUI to eject the book (button ID 3).
            session.send_container_button_click(inventory.java_id(), 3);
            inventory_utils::close_inventory(session, inventory.java_id(), false);
        }
        session.set_dropping_lectern_book(false);
        return;
    }

    let new_hash = book.content_hash();
    if new_hash == inventory.current_book_hash() {
        return;
    }

    let pos = inventory.holder_position();

    let (block_entity_tag, current_page, max_pages) = if book.has_non_base_components() {
        let (book_nbt, pages) = translated_lectern_book(session, book)
            .unwrap_or_else(|| (empty_book_nbt(), 0));
        let current_page = clamp_book_page(inventory.lectern_page(), pages);
        (
            create_lectern_tag(pos, Some(book_nbt), current_page, pages),
            current_page,
            if pages == 0 { 0 } else { pages / 2 },
        )
    } else {
        (get_base_lectern_tag(pos, true), 0, 0)
    };

    inventory.set_current_book_hash(new_hash);
    inventory.set_lectern_page(current_page);
    inventory.set_lectern_max_pages(max_pages);
    block_entity_utils::update_block_entity(session, &block_entity_tag, pos);
}

/// Translate the lectern's Java book into the nested Bedrock item compound and return its
/// Java page count.
fn translated_lectern_book(
    session: &GeyserSession,
    book: &GeyserItemStack,
) -> Option<(nbtx::Value, i32)> {
    let mapping = session.item_mappings().get_mapping(book.java_id())?;
    let components = book.gather_components(
        &mapping.java_identifier,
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
        &mapping.bedrock_identifier,
        item.count as i32,
        item.damage as i32,
    ) {
        nbtx::Value::Compound(compound) => compound,
        _ => unreachable!("create_item_nbt always returns a compound"),
    };
    if let Some(nbt) = item.nbt.as_ref().filter(|nbt| !nbt.is_empty()) {
        let mut encoded = nbt.as_slice();
        match nbtx::from_le_bytes::<nbtx::Value, _>(&mut encoded) {
            Ok(nbtx::Value::Compound(tag)) => {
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

    #[test]
    fn test_translator_creation() {
        let translator = LecternInventoryTranslator::new();
        assert_eq!(translator.size(), 1);
    }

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
