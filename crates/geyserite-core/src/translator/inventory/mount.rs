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

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::base::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};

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

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);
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

        // First, send player inventory (required for mount screens)
        let mut player_items: Vec<BedrockItemData> = Vec::with_capacity(36);
        for i in 0..36 {
            // Bedrock orders: hotbar first (0-8), then main inventory (9-35)
            // Java orders: main inventory first (9-35), then hotbar (36-44)
            let offset = if i < 9 { 27 } else { -9 };
            let java_slot = (self.size() as i32 + i + offset) as usize;
            let item = inventory.get_item(java_slot);
            let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
            player_items.push(bedrock_item.to_item_data());
        }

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

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);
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
