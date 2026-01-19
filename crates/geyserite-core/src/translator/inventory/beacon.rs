//! Beacon inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/BeaconInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/BeaconInventoryTranslator.java
//!
//! Handles the 1-slot beacon inventory:
//! - Slot 0: Payment item (iron/gold/diamond/emerald/netherite ingot)
//!
//! Also tracks the beacon's primary and secondary effects.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};

/// Beacon inventory translator
///
/// Beacon slot mappings:
/// - Java slot 0 → Bedrock BEACON_PAYMENT slot 27
///
/// Properties:
/// - Key 0: Power level (not used - beacon uses block position)
/// - Key 1: Primary effect ID (-1 = none)
/// - Key 2: Secondary effect ID (-1 = none)
pub struct BeaconInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl BeaconInventoryTranslator {
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(1),
        }
    }
}

impl Default for BeaconInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for BeaconInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        use bedrock_protocol_rs::packet::{ContainerOpenPacket, ContainerType as BedrockContainerType};

        let pos = inventory.holder_position();

        let packet = ContainerOpenPacket::for_block(
            inventory.bedrock_id() as i8,
            BedrockContainerType::Beacon,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

        inventory.set_displayed(true);
        tracing::debug!(
            "Opened beacon inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, _: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Beacon doesn't send ContainerClosePacket - session and force unused.
        inventory.set_displayed(false);
        tracing::debug!("Closed beacon inventory {}", inventory.bedrock_id());
    }

    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32) {
        use bedrock_protocol_rs::packet::{BlockEntityDataPacket, BlockPosition};

        // Property keys for beacon internal state
        const PROP_PRIMARY: i32 = 100;
        const PROP_SECONDARY: i32 = 101;

        // Java properties:
        // 0 = Power level (not used by beacon, uses block position)
        // 1 = Primary effect ID
        // 2 = Secondary effect ID
        match key {
            0 => {
                // Power level - beacon doesn't use this directly
                return;
            }
            1 => {
                // Primary effect ID (-1 = none, otherwise effect ID)
                let primary_id = if value == -1 { 0 } else { value };
                inventory.set_property(PROP_PRIMARY, primary_id);
            }
            2 => {
                // Secondary effect ID (-1 = none, otherwise effect ID)
                let secondary_id = if value == -1 { 0 } else { value };
                inventory.set_property(PROP_SECONDARY, secondary_id);
            }
            _ => return,
        }

        // Send BlockEntityDataPacket with updated beacon data
        let pos = inventory.holder_position();
        let primary_id = inventory.get_property(PROP_PRIMARY);
        let secondary_id = inventory.get_property(PROP_SECONDARY);

        // Build beacon NBT data manually
        // Format: Compound tag with "id", "x", "y", "z", "primary", "secondary"
        let nbt_data = build_beacon_nbt(pos, inventory.title(), primary_id, secondary_id);

        let packet = BlockEntityDataPacket::with_data(
            BlockPosition::new(pos.0, pos.1 as u32, pos.2),
            nbt_data,
        );
        session.send_packet(&packet);

        tracing::trace!(
            "Beacon property update: key={}, value={} (primary={}, secondary={})",
            key,
            value,
            primary_id,
            secondary_id
        );
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        match slot_data.container {
            ContainerSlotType::BeaconPayment => 0,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        match slot {
            0 => 27, // Payment slot
            _ => self.base.java_slot_to_bedrock(slot),
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        match slot {
            0 => BedrockContainerSlot::new(ContainerSlotType::BeaconPayment, 27),
            _ => self.base.java_slot_to_bedrock_container(slot, inventory),
        }
    }

    fn get_slot_type(&self, _: i32) -> SlotType {
        // All beacon slots are normal type - slot number unused.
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

/// Build NBT data for beacon block entity
///
/// Format: Compound tag with:
/// - "id": String = "Beacon"
/// - "x": Int
/// - "y": Int
/// - "z": Int
/// - "primary": Int (effect ID, 0 = none)
/// - "secondary": Int (effect ID, 0 = none)
/// - "CustomName": String (optional)
fn build_beacon_nbt(pos: (i32, i32, i32), name: &str, primary_id: i32, secondary_id: i32) -> Vec<u8> {
    use bytes::BufMut;

    let mut buf = Vec::with_capacity(128);

    // Compound tag (type 10)
    buf.put_u8(10);
    // Empty name for root (little-endian u16)
    buf.put_u16_le(0);

    // "id" = "Beacon" (string tag type 8)
    write_nbt_string(&mut buf, "id", "Beacon");

    // "x", "y", "z" (int tag type 3)
    write_nbt_int(&mut buf, "x", pos.0);
    write_nbt_int(&mut buf, "y", pos.1);
    write_nbt_int(&mut buf, "z", pos.2);

    // "primary" and "secondary" effect IDs
    write_nbt_int(&mut buf, "primary", primary_id);
    write_nbt_int(&mut buf, "secondary", secondary_id);

    // "CustomName" if not empty
    if !name.is_empty() {
        write_nbt_string(&mut buf, "CustomName", name);
    }

    // End tag
    buf.put_u8(0);

    buf
}

/// Write an NBT string tag (type 8)
fn write_nbt_string(buf: &mut Vec<u8>, name: &str, value: &str) {
    use bytes::BufMut;

    buf.put_u8(8); // String tag type
    buf.put_u16_le(name.len() as u16);
    buf.extend_from_slice(name.as_bytes());
    buf.put_u16_le(value.len() as u16);
    buf.extend_from_slice(value.as_bytes());
}

/// Write an NBT int tag (type 3)
fn write_nbt_int(buf: &mut Vec<u8>, name: &str, value: i32) {
    use bytes::BufMut;

    buf.put_u8(3); // Int tag type
    buf.put_u16_le(name.len() as u16);
    buf.extend_from_slice(name.as_bytes());
    buf.put_i32_le(value);
}
