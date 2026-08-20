//! Mount/Horse inventory translators
//!
//! Ported from: org/geysermc/geyser/translator/inventory/horse/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory/horse
//!
//! Mount inventories are entity-based and dynamically created when a player opens
//! a horse/donkey/llama inventory. They're different from block-based containers:
//! - Slot layout depends on entity type and whether it has chests
//! - Use HORSE_EQUIP and LEVEL_ENTITY slot types
//! - Sent via UpdateEquipPacket, not standard container packets
//!
//! # Wired into the live dispatch path (but NOT through `InventoryTranslatorRegistry`)
//!
//! Unlike block-based containers (chests, furnaces, ...), mount inventories are never looked up
//! by `ContainerType` through `translator/inventory/mod.rs::init_registry()`. Java's own
//! `InventoryTranslator.java` static registration table (`INVENTORY_TRANSLATORS`) has no `HORSE`
//! entry at all - mount screens arrive via a dedicated
//! `ClientboundMountScreenOpenPacket`/`JavaMountScreenOpenTranslator`, which always constructs
//! the right translator variant (`MountInventoryTranslator`/`DonkeyInventoryTranslator`/
//! `LlamaInventoryTranslator`) directly based on entity type and opens it without ever touching
//! the `ContainerType`-keyed registry. See
//! `translator/protocol/java/inventory/mount_screen_open.rs`, which is the real construction
//! site (mirroring `JavaMountScreenOpenTranslator#translate`).

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::base::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};

/// Compute the `PlayerInventory`-local slot index for a Bedrock-ordered player-inventory content
/// index (`0..36`, hotbar first then main inventory).
///
/// Ported from the index arithmetic Java inlines in two places that both need this exact
/// mapping: `InventoryUpdater#updateInventory`'s loop (`this.size + i + offset`, always resolving
/// to `Container#getItem`'s `>= this.size` branch, which delegates to
/// `playerInventory.getItem(slot - this.size + PLAYER_INVENTORY_OFFSET)`) and
/// `ChestedHorseInventoryTranslator#updateInventory`'s own inlined copy of the same loop. Pulled
/// out as pure arithmetic (no `&GeyserSession` needed) so it's unit-testable - constructing a
/// live `GeyserSession` in a unit test isn't practical (needs a real network `Connection`).
fn mount_player_inventory_local_slot(bedrock_order_index: usize) -> usize {
    // Bedrock orders: hotbar first (0-8), then main inventory (9-35).
    // Java orders (PlayerInventory's own local numbering): main inventory first (9-35), then
    // hotbar (36-44).
    if bedrock_order_index < 9 {
        bedrock_order_index + Inventory::PLAYER_INVENTORY_OFFSET + 27
    } else {
        bedrock_order_index
    }
}

/// Compute the `PlayerInventory`-local slot index for a combined Java container+player slot
/// number (`java_slot >= translator_size`) on a mount inventory.
///
/// Ported from: `Container#getItem`'s `slot - this.size + PLAYER_INVENTORY_OFFSET` delegation,
/// as used by `InventoryUpdater#updateSlot`'s `javaSlot >= translator.size` branch (reached via
/// `MountInventoryUpdater#updateSlot`'s `super.updateSlot(...)` call).
fn mount_player_inventory_local_slot_for_java_slot(java_slot: usize, translator_size: usize) -> usize {
    java_slot - translator_size + Inventory::PLAYER_INVENTORY_OFFSET
}

/// Build the 36-slot Bedrock player-inventory content list (hotbar first, then main inventory),
/// reading live values from `session`'s own `PlayerInventory`.
///
/// This reads from `session.player_inventory()` rather than the mount's own `Inventory` because,
/// unlike Java's `Container` (which overrides `getItem` to transparently delegate to
/// `PlayerInventory` for any slot `>= size`), this port's plain `Inventory` type has no such
/// delegation and never stores player-inventory slots at all - `Inventory::get_item` just returns
/// `GeyserItemStack::EMPTY` for any out-of-bounds slot. Calling `inventory.get_item(size + i)`
/// here (as this function used to, before this fix) would therefore always report the player's
/// own inventory as empty.
///
/// Ported from: the player-inventory loop shared by
/// `org/geysermc/geyser/inventory/updater/InventoryUpdater#updateInventory` (reached by
/// `MountInventoryTranslator` via `MountInventoryUpdater#updateInventory`'s `super` call) and
/// `ChestedHorseInventoryTranslator#updateInventory`'s own inlined copy of the same loop.
fn mount_player_inventory_contents(
    session: &GeyserSession,
) -> Vec<bedrock_protocol_rs::packet::ItemData> {
    use crate::translator::item::ItemTranslator;

    let player_inv = session.player_inventory().read();
    (0..36usize)
        .map(|i| {
            let local_slot = mount_player_inventory_local_slot(i);
            let item = player_inv.get_item(local_slot);
            ItemTranslator::translate_to_bedrock(session, item).to_item_data()
        })
        .collect()
}

/// Update a single Java slot for a mount-style inventory (horse, chested horse, llama, ...).
///
/// `size` is the translator's own container-local size (`InventoryTranslator::size()`), not
/// `inventory.size()` - matches Java, where this uses `translator.size`, and both
/// `MountInventoryTranslator`/`ChestedHorseInventoryTranslator` reach this exact behavior
/// unchanged, since neither overrides `updateSlot` in Java (both only reach it via
/// `AbstractMountInventoryTranslator#updateSlot` -> `MountInventoryUpdater#updateSlot`).
///
/// Ported from: `org/geysermc/geyser/inventory/updater/MountInventoryUpdater#updateSlot` (and
/// the `InventoryUpdater#updateSlot` base-class branch it calls via `super`).
fn mount_update_slot(
    session: &GeyserSession,
    inventory: &Inventory,
    size: usize,
    bedrock_slot: i32,
    java_slot: usize,
) {
    use bedrock_protocol_rs::packet::InventorySlotPacket;
    use crate::translator::item::ItemTranslator;

    if java_slot >= size {
        // Player-inventory-backed slot: matches `InventoryUpdater#updateSlot`'s
        // `javaSlot >= translator.size` branch, which sends to the persistent Bedrock
        // `ContainerId.INVENTORY` (0) container, reading from `PlayerInventory` (via
        // `Container#getItem`'s delegation in Java) rather than the mount's own storage.
        let local_slot = mount_player_inventory_local_slot_for_java_slot(java_slot, size);
        let player_inv = session.player_inventory().read();
        let item = player_inv.get_item(local_slot);
        let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
        let packet = InventorySlotPacket::new(0, bedrock_slot as u32, bedrock_item.to_item_data());
        session.send_packet(&packet);
    } else {
        // Container-local slot: matches `MountInventoryUpdater#updateSlot`'s own body (reached
        // when `super.updateSlot(...)` returns false), sending to the mount's own Bedrock
        // container id.
        let item = inventory.get_item(java_slot);
        let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
        let packet = InventorySlotPacket::new(
            inventory.bedrock_id() as u32,
            bedrock_slot as u32,
            bedrock_item.to_item_data(),
        );
        session.send_packet(&packet);
    }
}

/// Horse/mount inventory translator
///
/// For regular horses (including skeleton/zombie horses):
/// - Slot 0: Saddle
/// - Slot 1: Horse armor (not for skeleton/zombie horses)
pub struct MountInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl MountInventoryTranslator {
    pub fn new(size: usize) -> Self {
        Self {
            base: BaseInventoryTranslator::new(size),
        }
    }
}

impl InventoryTranslator for MountInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn prepare_inventory(&self, _: &GeyserSession, _: &mut Inventory) -> bool {
        // Matches Java: AbstractMountInventoryTranslator.prepareInventory() returns
        // true unconditionally - mount inventories don't need preparation, they're
        // tied to an entity. Session and inventory parameters intentionally unused.
        true
    }

    fn open_inventory(&self, _: &GeyserSession, _: &mut Inventory) {
        // Mount inventories are opened via UpdateEquipPacket, not ContainerOpenPacket.
        // Session and inventory parameters unused - no packet sent.
    }

    fn close_inventory(&self, _: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Known Geyser limitation: There's no reliable way to force-close a mount inventory
        // on Bedrock. Unlike block-based containers which can use ContainerClosePacket,
        // mount inventories are entity-based screens that Bedrock manages differently.
        //
        // When Java server sends a container close, we can only mark it as not displayed
        // on our end. This can cause de-sync if Java closes the inventory server-side
        // but Bedrock client still has the screen open.
        //
        // Potential workarounds that could be investigated:
        // - Sending a dismount/remount sequence (would be disruptive to player)
        // - Sending entity metadata updates to hide inventory somehow
        // - Sending empty inventory contents to indicate "closed" state
        //
        // This matches Java Geyser's behavior - it has the same Bedrock limitation.
        // See: org/geysermc/geyser/translator/inventory/horse/AbstractMountInventoryTranslator.java
        inventory.set_displayed(false);
    }

    fn update_property(&self, _: &GeyserSession, _: &mut Inventory, _: i32, _: i32) {
        // Mounts don't have properties - all parameters unused.
    }

    /// Matches Java: `AbstractMountInventoryTranslator#updateInventory` delegates to
    /// `MountInventoryUpdater#updateInventory`, which first calls `super.updateInventory(...)`
    /// (resends the player's own 36-slot inventory - see [`mount_player_inventory_contents`])
    /// and then sends the mount's own container-local contents, reindexed through
    /// `javaSlotToBedrock` (identity for this translator, since it doesn't override
    /// `java_slot_to_bedrock` away from `BaseInventoryTranslator`'s passthrough for
    /// `slot < size`).
    ///
    /// Before this fix this delegated straight to `self.base.update_inventory`, which never
    /// resent the player inventory at all - `BaseInventoryTranslator::update_inventory` is only
    /// correct for block containers, where Bedrock's persistent inventory pane stays in sync on
    /// its own.
    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        use bedrock_protocol_rs::packet::{InventoryContentPacket, ItemData as BedrockItemData};
        use crate::translator::item::ItemTranslator;

        let player_items = mount_player_inventory_contents(session);
        let player_packet = InventoryContentPacket::with_contents(0, player_items);
        session.send_packet(&player_packet);

        let size = self.size();
        let mut bedrock_items = vec![BedrockItemData::default(); size];
        for java_slot in 0..size {
            let bedrock_slot = self.java_slot_to_bedrock(java_slot as i32);
            if bedrock_slot >= 0 && (bedrock_slot as usize) < size {
                let item = inventory.get_item(java_slot);
                bedrock_items[bedrock_slot as usize] = ItemTranslator::translate_to_bedrock(session, item).to_item_data();
            }
        }
        let horse_packet = InventoryContentPacket::with_contents(inventory.bedrock_id() as u32, bedrock_items);
        session.send_packet(&horse_packet);
    }

    /// Ported from: `MountInventoryUpdater#updateSlot` (via
    /// `AbstractMountInventoryTranslator#updateSlot`) - see [`mount_update_slot`].
    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        let bedrock_slot = self.java_slot_to_bedrock(slot as i32);
        mount_update_slot(session, inventory, self.size(), bedrock_slot, slot);
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        if slot_data.container == ContainerSlotType::HorseEquip {
            return slot_data.slot;
        }
        self.base.bedrock_slot_to_java(slot_data)
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        self.base.java_slot_to_bedrock(slot)
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        // Slots 0 and 1 are equipment (saddle/armor)
        if slot == 0 || slot == 1 {
            return BedrockContainerSlot::new(ContainerSlotType::HorseEquip, slot);
        }
        self.base.java_slot_to_bedrock_container(slot, inventory)
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        self.base.get_slot_type(java_slot)
    }

    fn create_inventory(
        &self,
        _session: &GeyserSession,
        name: String,
        window_id: i32,
        _container_type: ContainerType,
    ) -> Inventory {
        // Mount inventories don't have a ContainerType
        Inventory::with_title(window_id, self.size(), None, name)
    }
}

/// Chested horse inventory translator (donkey/mule/llama base)
///
/// For horses with chests attached:
/// - Slot 0 or 1: Equipment (saddle for donkey, carpet for llama)
/// - Other slots: Chest storage (15 for donkey/mule, variable for llama)
///
/// The `equip_slot` determines which Java slot is the visible equipment slot.
pub struct ChestedHorseInventoryTranslator {
    base: BaseInventoryTranslator,
    /// Number of chest storage slots
    chest_size: usize,
    /// Which Java slot is the equipment slot (0 for donkey, 1 for llama)
    equip_slot: usize,
}

impl ChestedHorseInventoryTranslator {
    pub fn new(size: usize, equip_slot: usize) -> Self {
        Self {
            base: BaseInventoryTranslator::new(size),
            chest_size: size.saturating_sub(2), // Total size minus the 2 equipment slots
            equip_slot,
        }
    }

    /// Create a donkey/mule inventory translator
    ///
    /// Donkeys and mules have saddle at slot 0, invisible armor slot at 1
    pub fn donkey(size: usize) -> Self {
        Self::new(size, 0)
    }

    /// Create a llama inventory translator
    ///
    /// Llamas have invisible saddle slot at 0, carpet at slot 1
    pub fn llama(size: usize) -> Self {
        Self::new(size, 1)
    }
}

impl InventoryTranslator for ChestedHorseInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn prepare_inventory(&self, _: &GeyserSession, _: &mut Inventory) -> bool {
        // Matches Java: AbstractMountInventoryTranslator.prepareInventory() returns
        // true unconditionally - chested horse inventories don't need preparation,
        // they're tied to an entity.
        true
    }

    fn open_inventory(&self, _: &GeyserSession, _: &mut Inventory) {
        // Opened via UpdateEquipPacket - session and inventory unused.
    }

    fn close_inventory(&self, _: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Session and force unused - same limitation as base mount translator.
        inventory.set_displayed(false);
    }

    fn update_property(&self, _: &GeyserSession, _: &mut Inventory, _: i32, _: i32) {
        // No properties - all parameters unused.
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        use bedrock_protocol_rs::packet::{InventoryContentPacket, ItemData as BedrockItemData};
        use crate::translator::item::ItemTranslator;

        // First, send player inventory (required for mount screens). Reads from
        // `session.player_inventory()`, not `inventory` - see `mount_player_inventory_contents`'s
        // doc comment for why `inventory.get_item(size + i)` (this loop's shape before this fix)
        // always reported the player's own inventory as empty.
        let player_items = mount_player_inventory_contents(session);

        // Container ID 0 is player inventory
        let content_packet = InventoryContentPacket::with_contents(0, player_items);
        session.send_packet(&content_packet);

        // Then, send horse inventory
        let horse_size = self.chest_size + 1; // chest slots + 1 equipment slot
        let mut horse_items: Vec<BedrockItemData> = Vec::with_capacity(horse_size);

        // First slot is always the visible equipment (saddle or carpet)
        let equip_item = inventory.get_item(self.equip_slot);
        let bedrock_equip = ItemTranslator::translate_to_bedrock(session, equip_item);
        horse_items.push(bedrock_equip.to_item_data());

        // Remaining slots are chest storage
        for i in 1..horse_size {
            let item = inventory.get_item(i + 1); // Skip the invisible slot
            let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
            horse_items.push(bedrock_item.to_item_data());
        }

        let horse_packet = InventoryContentPacket::with_contents(
            inventory.bedrock_id() as u32,
            horse_items,
        );
        session.send_packet(&horse_packet);
    }

    /// Matches Java: `ChestedHorseInventoryTranslator` doesn't override `updateSlot`, so it
    /// reaches the same `MountInventoryUpdater#updateSlot` behavior as
    /// [`MountInventoryTranslator`] unchanged - see [`mount_update_slot`]. Before this fix this
    /// delegated to `self.base.update_slot`, which always routed to the mount's own Bedrock
    /// container id, never the player-inventory-backed `ContainerId.INVENTORY` (0) container
    /// for `slot >= size`.
    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        let bedrock_slot = self.java_slot_to_bedrock(slot as i32);
        mount_update_slot(session, inventory, self.size(), bedrock_slot, slot);
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        match slot_data.container {
            ContainerSlotType::HorseEquip => self.equip_slot as i32,
            ContainerSlotType::LevelEntity => slot_data.slot + 1, // Chest slots are offset by 1
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        // Equipment slot at equip_slot maps to 0
        if slot == 0 && self.equip_slot == 0 {
            return 0;
        }
        // Chest slots are offset by 1
        if slot < self.size() as i32 {
            return slot - 1;
        }
        self.base.java_slot_to_bedrock(slot)
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        if slot == self.equip_slot as i32 {
            return BedrockContainerSlot::new(ContainerSlotType::HorseEquip, 0);
        }
        // Accommodate for the lack of one slot (saddle or armor)
        if slot < self.size() as i32 {
            return BedrockContainerSlot::new(ContainerSlotType::LevelEntity, slot - 1);
        }
        self.base.java_slot_to_bedrock_container(slot, inventory)
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        self.base.get_slot_type(java_slot)
    }

    fn create_inventory(
        &self,
        _session: &GeyserSession,
        name: String,
        window_id: i32,
        _container_type: ContainerType,
    ) -> Inventory {
        Inventory::with_title(window_id, self.size(), None, name)
    }
}

/// Type aliases for specific mount types
pub type DonkeyInventoryTranslator = ChestedHorseInventoryTranslator;
pub type LlamaInventoryTranslator = ChestedHorseInventoryTranslator;

#[cfg(test)]
mod tests {
    use super::*;

    // ==================== Player-inventory addressing (update_inventory/update_slot fix) ====================

    #[test]
    fn player_inventory_local_slot_maps_bedrock_hotbar_to_java_hotbar_range() {
        // Bedrock content-order indices 0-8 (hotbar) -> PlayerInventory local slots 36-44,
        // matching Java's `InventoryUpdater#updateInventory` offset arithmetic
        // (`this.size + i + 27`, which - once delegated through `Container#getItem` - resolves
        // to `playerInventory.getItem(i + 36)`).
        assert_eq!(mount_player_inventory_local_slot(0), 36);
        assert_eq!(mount_player_inventory_local_slot(8), 44);
    }

    #[test]
    fn player_inventory_local_slot_maps_bedrock_main_inv_to_java_main_inv_range() {
        // Bedrock content-order indices 9-35 (main inventory) -> PlayerInventory local slots
        // 9-35 unchanged.
        assert_eq!(mount_player_inventory_local_slot(9), 9);
        assert_eq!(mount_player_inventory_local_slot(35), 35);
    }

    #[test]
    fn player_inventory_local_slot_for_java_slot_matches_containers_getitem_delegation() {
        // Matches Java's `Container#getItem`: `playerInventory.getItem(slot - size +
        // PLAYER_INVENTORY_OFFSET)`. A donkey with 15 chest slots has translator size 17
        // (2 equip + 15 chest); java_slot 17 is the first combined "player inventory" slot,
        // which must map to PlayerInventory's own local slot 9 (start of main inventory).
        assert_eq!(mount_player_inventory_local_slot_for_java_slot(17, 17), 9);
        // java_slot 17 + 35 = 52 is the last main-inventory slot -> local slot 44 (end of
        // hotbar, since Java's PlayerInventory local numbering runs main-inv 9-35 then hotbar
        // 36-44, 27 slots + 9 hotbar slots = 36 total... concretely: 52 - 17 + 9 = 44.
        assert_eq!(mount_player_inventory_local_slot_for_java_slot(52, 17), 44);
    }

    #[test]
    fn test_mount_slot_mapping() {
        let translator = MountInventoryTranslator::new(2);

        // Equipment slots should be HORSE_EQUIP
        let inv = Inventory::new(1, 2, None);
        let slot0 = translator.java_slot_to_bedrock_container(0, &inv);
        assert_eq!(slot0.container, ContainerSlotType::HorseEquip);
        assert_eq!(slot0.slot, 0);

        let slot1 = translator.java_slot_to_bedrock_container(1, &inv);
        assert_eq!(slot1.container, ContainerSlotType::HorseEquip);
        assert_eq!(slot1.slot, 1);
    }

    #[test]
    fn test_donkey_slot_mapping() {
        // Donkey with 15 chest slots = 17 total (2 equip + 15 chest)
        let translator = ChestedHorseInventoryTranslator::donkey(17);

        let inv = Inventory::new(1, 17, None);

        // Equip slot 0 (saddle) maps to HORSE_EQUIP 0
        let saddle = translator.java_slot_to_bedrock_container(0, &inv);
        assert_eq!(saddle.container, ContainerSlotType::HorseEquip);
        assert_eq!(saddle.slot, 0);

        // Slot 2 (first chest slot) maps to LEVEL_ENTITY 1
        let chest = translator.java_slot_to_bedrock_container(2, &inv);
        assert_eq!(chest.container, ContainerSlotType::LevelEntity);
        assert_eq!(chest.slot, 1);
    }

    #[test]
    fn test_llama_slot_mapping() {
        // Llama with 15 chest slots = 17 total
        let translator = ChestedHorseInventoryTranslator::llama(17);

        let inv = Inventory::new(1, 17, None);

        // Equip slot 1 (carpet) maps to HORSE_EQUIP 0
        let carpet = translator.java_slot_to_bedrock_container(1, &inv);
        assert_eq!(carpet.container, ContainerSlotType::HorseEquip);
        assert_eq!(carpet.slot, 0);
    }
}
