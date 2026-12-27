//! What the kinds of inventories have in common, and where they differ
//!
//! Ported from: org/geysermc/geyser/translator/inventory/InventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/BaseInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/AbstractBlockInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory

use std::collections::BTreeSet;
use std::sync::Arc;

use bedrock_protocol_rs::packet::ItemStackRequest;

use super::request::Rejected;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, InventoryHolder, SlotType,
};
use crate::session::GeyserSession;

/// The slots of the player that are part of every window
pub const PLAYER_INVENTORY_SIZE: i32 = 36;
/// The first of them in the player's own inventory
pub const PLAYER_INVENTORY_OFFSET: i32 = 9;

/// What became of a request: the slots to report to the client, unless it was rejected
pub type Outcome = Result<BTreeSet<i32>, Rejected>;

/// Where the item of a window's slot is stored
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowSlot {
    /// In the container
    Own(usize),
    /// In the player's inventory
    Player(usize),
}

/// A move of an item that the client asks for. Slots are `None` for the cursor.
#[derive(Debug, Clone, Copy)]
pub struct Placement<'a> {
    pub source: ContainerSlotType,
    pub source_slot: Option<i32>,
    pub destination: ContainerSlotType,
    pub destination_slot: Option<i32>,
    /// The Java identifier of what is moved
    pub item: Option<&'a str>,
}

/// The slots of a window, and how both editions number them.
///
/// Java puts the 36 slots of the player behind those of the container. Bedrock has names for
/// the different kinds of slots, and another number for each.
pub trait SlotTranslator: Send + Sync {
    /// The slots that the inventory adds to those of the player
    fn size(&self) -> i32;

    /// All slots of the window
    fn window_size(&self) -> i32 {
        self.size() + PLAYER_INVENTORY_SIZE
    }

    /// The amount of crafting slots, or -1
    fn grid_size(&self) -> i32 {
        -1
    }

    /// The first Java slot that belongs to the player
    fn player_offset(&self) -> i32 {
        self.size()
    }

    fn hotbar_offset(&self) -> i32 {
        self.player_offset() + 27
    }

    /// The Bedrock name of each of the container's Java slots
    fn own_slots(&self) -> &[BedrockContainerSlot] {
        &[]
    }

    /// The Java slot that Bedrock's `CREATED_OUTPUT` stands for
    fn output_slot(&self) -> Option<i32> {
        None
    }

    /// Usually Bedrock's number of a slot doesn't matter if the window has only one of its kind. For
    /// these Java uses it anyway.
    fn numbered_slots(&self) -> &[ContainerSlotType] {
        &[]
    }

    fn window_slot(&self, slot: i32) -> Option<WindowSlot> {
        let offset = self.player_offset();
        if (0..offset).contains(&slot) {
            Some(WindowSlot::Own(slot as usize))
        } else if (offset..self.window_size()).contains(&slot) {
            Some(WindowSlot::Player((slot - offset + PLAYER_INVENTORY_OFFSET) as usize))
        } else {
            None
        }
    }

    /// Whether what is put into a slot gets a net id of its own
    fn has_net_ids(&self, _slot: i32) -> bool {
        true
    }

    fn bedrock_slot_to_java(&self, container: ContainerSlotType, slot: i32) -> i32 {
        use ContainerSlotType::{CreatedOutput, Hotbar, HotbarAndInventory, Inventory};
        match container {
            HotbarAndInventory | Hotbar | Inventory if slot >= 9 => slot + self.player_offset() - 9,
            HotbarAndInventory | Hotbar | Inventory => slot + self.hotbar_offset(),
            CreatedOutput if self.output_slot().is_some() => self.output_slot().unwrap_or(slot),
            _ => {
                let mut same_kind = (0..).zip(self.own_slots()).filter(|(_, own)| own.container == container);
                match (same_kind.next(), same_kind.next()) {
                    (None, _) => slot,
                    (Some((only, _)), None) if !self.numbered_slots().contains(&container) => only,
                    // Slots that don't exist have a number as well
                    (Some((first, own)), _) => slot - own.slot + first,
                }
            }
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        let player_slot = slot - self.player_offset();
        match player_slot {
            27.. => player_slot - 27,
            0.. => player_slot + 9,
            _ => self.own_slots().get(slot as usize).map_or(slot, |own| own.slot),
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32) -> BedrockContainerSlot {
        let player_slot = slot - self.player_offset();
        let container = match player_slot {
            27.. => ContainerSlotType::Hotbar,
            0.. => ContainerSlotType::Inventory,
            _ => {
                return self
                    .own_slots()
                    .get(slot as usize)
                    .copied()
                    .unwrap_or(BedrockContainerSlot::new(ContainerSlotType::Unknown, slot))
            }
        };
        BedrockContainerSlot::new(container, self.java_slot_to_bedrock(slot))
    }

    fn slot_type(&self, _slot: i32) -> SlotType {
        SlotType::Normal
    }

    /// Whether Java doesn't allow the item to be where Bedrock puts it. For example, looms use
    /// this for items that are dyes in Bedrock but not in Java.
    fn rejects_item_place(&self, _placement: &Placement) -> bool {
        false
    }

    /// Whether the client uses up the input itself when it takes the result
    fn consumes_inputs(&self) -> bool {
        false
    }
}

/// How an inventory is shown to the Bedrock client.
///
/// The methods get the [`InventoryHolder`] rather than its locked inventory: showing items
/// needs those of the player, and what happens on the way may touch the same inventory again.
pub trait InventoryTranslator: SlotTranslator {
    fn updater(&self) -> Updater;

    /// The block that Bedrock needs for this inventory
    fn block_holder(&self) -> Option<&BlockInventoryHolder> {
        None
    }

    /// Sometime in 1.21, Bedrock just broke the ContainerClosePacket for some blocks. Those are
    /// broken and replaced instead.
    fn closes_with_packet(&self) -> bool {
        false
    }

    /// Whether the client needs some time between the block and its inventory
    fn requires_opening_delay(&self, inventory: &Inventory) -> bool {
        self.block_holder().is_some() && !inventory.is_using_real_block()
    }

    /// Whether a new inventory should be prepared, or the previous one can be used again.
    fn can_reuse_inventory(
        &self,
        session: &GeyserSession,
        inventory: &Inventory,
        previous: &Inventory,
    ) -> bool {
        is_same_kind(inventory, previous)
            && self.block_holder().is_none_or(|holder| holder.can_reuse_container(session, previous))
    }

    /// Bedrock requires a block or an entity to exist before it opens its inventory.
    /// Returns whether it does now.
    fn prepare_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) -> bool {
        self.block_holder().is_none_or(|block| block.prepare_inventory(session, holder))
    }

    fn open_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) {
        if let Some(block) = self.block_holder() {
            block.open_inventory(session, holder);
        }
    }

    /// Closes the inventory and cleans up what was prepared for it
    fn close_inventory(&self, session: &GeyserSession, holder: &InventoryHolder, _force: bool) {
        if let Some(block) = self.block_holder() {
            block.close_inventory(session, holder, self.closes_with_packet());
        }
    }

    fn update_property(
        &self,
        _session: &GeyserSession,
        _holder: &InventoryHolder,
        _key: i32,
        _value: i32,
    ) {
    }

    fn update_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) {
        self.updater().update_inventory(session, holder);
    }

    fn update_slot(&self, session: &GeyserSession, holder: &InventoryHolder, slot: i32) {
        self.updater().update_slot(session, holder, slot);
    }

    fn create_inventory(
        &self,
        session: &GeyserSession,
        title: String,
        window_id: i32,
        container_type: Option<ContainerType>,
    ) -> Inventory {
        let title = if session.integrated_pack_active() {
            format!("{}{title}", integrated_pack_prefix(container_type))
        } else {
            title
        };
        let mut inventory =
            Inventory::with_title(window_id, self.size() as usize, container_type, title);
        session.avoid_used_bedrock_id(&mut inventory);
        inventory
    }

    /// Answers a request that isn't handled as usual, e.g. renaming in an anvil
    fn translate_special_request(
        &self,
        _session: &GeyserSession,
        _holder: &Arc<InventoryHolder>,
        _request: &ItemStackRequest,
    ) -> Option<Outcome> {
        None
    }

    fn is_smithing(&self) -> bool {
        false
    }
}

/// What the integrated pack recognizes a window by. Color codes, even invalid ones like these, keep
/// the client from cropping a long title.
///
/// Ported from: `Container.getIntegratedPackTitlePrefix`
fn integrated_pack_prefix(container_type: Option<ContainerType>) -> &'static str {
    match container_type {
        Some(ContainerType::Generic9x1) => "§z§1§r",
        Some(ContainerType::Generic9x2) => "§z§2§r",
        Some(ContainerType::Generic9x3 | ContainerType::Jukebox) => "§z§3§r",
        Some(ContainerType::Generic9x4) => "§z§4§r",
        Some(ContainerType::Generic9x5) => "§z§5§r",
        Some(ContainerType::Generic9x6) => "§z§6§r",
        _ => "",
    }
}

/// Ported from: `InventoryTranslator.canReuseInventory`
fn is_same_kind(inventory: &Inventory, previous: &Inventory) -> bool {
    inventory.container_type().is_some()
        && inventory.container_type() == previous.container_type()
        && inventory.title() == previous.title()
        && inventory.size() == previous.size()
        // Finally, ensure that the previous inventory has been initialized
        && (previous.holder_id() != -1 || previous.holder_position() != (0, 0, 0))
}

/// The translators by the type Java gives an inventory
#[derive(Default)]
pub struct InventoryTranslatorRegistry {
    translators: std::collections::HashMap<ContainerType, Arc<dyn InventoryTranslator>>,
}

impl InventoryTranslatorRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        container_type: ContainerType,
        translator: Arc<dyn InventoryTranslator>,
    ) {
        self.translators.insert(container_type, translator);
    }

    pub fn get(&self, container_type: ContainerType) -> Option<Arc<dyn InventoryTranslator>> {
        self.translators.get(&container_type).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::inventory::init_registry;

    #[tokio::test]
    async fn the_integrated_pack_recognizes_chests_by_their_title() {
        let session = GeyserSession::for_test().await;
        let title = |kind| {
            let translator = init_registry().get(kind).unwrap();
            translator.create_inventory(&session, "Loot".to_string(), 1, Some(kind)).title().to_string()
        };
        assert_eq!(title(ContainerType::Generic9x3), "Loot");
        session.set_integrated_pack_active(true);
        assert_eq!(title(ContainerType::Generic9x1), "§z§1§rLoot");
        assert_eq!(title(ContainerType::Generic9x6), "§z§6§rLoot");
        assert_eq!(title(ContainerType::Jukebox), "§z§3§rLoot");
        assert_eq!(title(ContainerType::Hopper), "Loot");
    }
}
