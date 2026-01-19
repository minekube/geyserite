//! Lectern inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/LecternInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/LecternInventoryTranslator.java
//!
//! Handles the lectern inventory which displays books.
//! Special handling is needed because:
//! - Java opens lectern first, then sends book content
//! - Bedrock uses block entity NBT to display book pages
//! - Virtual lecterns (from JavaOpenBookTranslator) don't have real blocks

use std::sync::atomic::{AtomicBool, Ordering};

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};
use crate::util::{block_entity_utils, inventory_utils};

/// Lectern inventory translator
///
/// Lectern slot mappings:
/// - Java slot 0 → Bedrock slot 0 (book)
///
/// Special behavior:
/// - receivedBook tracks whether the book content has been received
/// - Virtual lecterns (from player inventory) skip block placement
pub struct LecternInventoryTranslator {
    base: BaseInventoryTranslator,
    /// Tracks whether we've received the book from the Java server
    /// Java opens the lectern first, then sends the book content
    received_book: AtomicBool,
}

impl LecternInventoryTranslator {
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(1),
            received_book: AtomicBool::new(false),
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
        // Check if this is a virtual lectern from JavaOpenBookTranslator
        // Virtual lecterns have the special FAKE_LECTERN_WINDOW_ID (-69)
        let is_virtual = inventory.java_id() == super::super::protocol::java::inventory::open_book::FAKE_LECTERN_WINDOW_ID;

        if is_virtual {
            // Virtual lectern - book is already in the container from player inventory
            // Update the book display immediately
            let item = inventory.get_item(0).clone();
            if !item.is_empty() {
                send_book_block_entity(session, inventory, &item);
            }
            self.received_book.store(true, Ordering::Release);
        } else {
            // Real lectern - we need to wait for the book content
            self.received_book.store(false, Ordering::Release);
        }

        // Call base preparation
        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        // Only open if we've received the book and we're not dropping the book
        if self.received_book.load(Ordering::Acquire) && !session.is_dropping_lectern_book() {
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
        // Closing lecterns is special - we need to send an empty lectern tag
        // to kick the client out of the inventory
        let pos = inventory.holder_position();

        // Send base lectern tag (empty) to close the inventory
        let base_tag = build_base_lectern_tag(pos, 0);
        block_entity_utils::update_block_entity(session, &base_tag, pos);

        // Reset pending inventory ID since lecterns don't send ContainerClosePacket
        session.set_pending_or_current_bedrock_inventory_id(-1);

        // Mark as not displayed
        inventory.set_displayed(false);

        // Check if this was a real lectern block (not a virtual one)
        let is_virtual = inventory.java_id() == super::super::protocol::java::inventory::open_book::FAKE_LECTERN_WINDOW_ID;
        let is_using_real_block = !is_virtual; // Simplified - real lecterns use real blocks

        if is_using_real_block {
            // Restore the lectern block entity after a delay if force-closing
            // For now, just do it immediately (delay would require async)
            restore_lectern(session, pos);
        }

        // Bedrock doesn't reply with ContainerClosePacket for lecterns
        session.set_closing_inventory(false);
        inventory_utils::open_pending_inventory(session);

        tracing::debug!(
            "Closed lectern inventory {} at {:?} (force={}, real_block={})",
            inventory.bedrock_id(),
            pos,
            force,
            is_using_real_block
        );
    }

    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32) {
        if key == 0 {
            // Lectern page update - Java sends page*2, we divide by 2
            let bedrock_page = value / 2;

            // Store the page in the inventory's properties
            inventory.set_property(0, bedrock_page);

            // Update the block entity tag with new page
            let pos = inventory.holder_position();
            // Get current page count from property 1 (if set)
            let total_pages = inventory.get_property(1);
            let updated_tag = build_base_lectern_tag(pos, total_pages);
            block_entity_utils::update_block_entity(session, &updated_tag, pos);
        }
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        let item = inventory.get_item(0).clone();
        if !item.is_empty() {
            let is_dropping = session.is_dropping_lectern_book();

            // Send the book block entity data
            send_book_block_entity(session, inventory, &item);

            if !self.received_book.load(Ordering::Acquire) && !is_dropping {
                self.received_book.store(true, Ordering::Release);
                // Now that we have the book, trigger opening the inventory
                // Note: open_inventory requires &mut Inventory so we call it through prepare/display flow
                tracing::debug!("Received book for lectern inventory {}", inventory.java_id());
            }
        }

        // Also update via base
        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);

        if slot == 0 {
            let item = inventory.get_item(0).clone();
            if !item.is_empty() {
                send_book_block_entity(session, inventory, &item);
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

/// Send the book block entity data to the client
///
/// Translates the Java book item to Bedrock block entity NBT.
fn send_book_block_entity(
    session: &GeyserSession,
    inventory: &Inventory,
    book: &crate::inventory::GeyserItemStack,
) {
    // If we're dropping the book, send a button click to eject it
    if session.is_dropping_lectern_book() {
        let is_virtual = inventory.java_id() == super::super::protocol::java::inventory::open_book::FAKE_LECTERN_WINDOW_ID;
        if !is_virtual {
            // Send button click to eject book (button ID 3)
            session.send_container_button_click(inventory.java_id(), 3);
            session.set_dropping_lectern_book(false);
            inventory_utils::close_inventory(session, inventory.java_id(), false);
        }
        return;
    }

    // Build and send block entity tag
    let pos = inventory.holder_position();
    let pages = get_book_page_count(book);
    let block_entity_tag = build_base_lectern_tag(pos, pages);
    block_entity_utils::update_block_entity(session, &block_entity_tag, pos);
}

/// Restore a lectern block after closing
fn restore_lectern(session: &GeyserSession, pos: (i32, i32, i32)) {
    // Check if the lectern still has a book
    let has_book = session.is_lectern_with_book(pos.0, pos.1, pos.2);
    let tag = build_base_lectern_tag(pos, if has_book { 1 } else { 0 });
    block_entity_utils::update_block_entity(session, &tag, pos);
}

/// Get the page count from a book item
fn get_book_page_count(book: &crate::inventory::GeyserItemStack) -> i32 {
    // Check NBT for page count
    // Written books have "pages" array in NBT
    // For now, return a default - proper implementation needs component parsing
    if !book.is_empty() {
        // Assume at least 1 page if there's a book
        1
    } else {
        0
    }
}

/// Build base lectern NBT tag
fn build_base_lectern_tag(pos: (i32, i32, i32), total_pages: i32) -> nbtx::Value {
    use nbtx::Value;

    let mut compound = std::collections::HashMap::new();
    compound.insert("id".to_string(), Value::String("Lectern".to_string()));
    compound.insert("x".to_string(), Value::Int(pos.0));
    compound.insert("y".to_string(), Value::Int(pos.1));
    compound.insert("z".to_string(), Value::Int(pos.2));
    compound.insert("hasBook".to_string(), Value::Byte(if total_pages > 0 { 1 } else { 0 }));
    compound.insert("page".to_string(), Value::Int(0));
    compound.insert("totalPages".to_string(), Value::Int(total_pages));

    Value::Compound(compound)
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
    fn test_base_lectern_tag() {
        let tag = build_base_lectern_tag((10, 64, 20), 5);
        if let nbtx::Value::Compound(compound) = tag {
            assert_eq!(compound.get("x"), Some(&nbtx::Value::Int(10)));
            assert_eq!(compound.get("y"), Some(&nbtx::Value::Int(64)));
            assert_eq!(compound.get("z"), Some(&nbtx::Value::Int(20)));
            assert_eq!(compound.get("totalPages"), Some(&nbtx::Value::Int(5)));
            assert_eq!(compound.get("hasBook"), Some(&nbtx::Value::Byte(1)));
        } else {
            panic!("Expected compound tag");
        }
    }
}
