//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MobEquipmentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MobEquipmentPacket.java

use crate::types::ItemData;
use crate::wire::prelude::*;

/// The item that an entity holds
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 31, internal = true)]
pub struct MobEquipmentPacket {
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    #[wire(NetworkItemStack)]
    pub item: ItemData,
    pub inventory_slot: u8,
    pub hotbar_slot: u8,
    pub container_id: i8,
}

impl MobEquipmentPacket {
    pub fn new(runtime_entity_id: u64, item: ItemData) -> Self {
        Self { runtime_entity_id, item, ..Self::default() }
    }

    pub fn with_inventory_slot(mut self, slot: u8) -> Self {
        self.inventory_slot = slot;
        self
    }

    pub fn with_hotbar_slot(mut self, slot: u8) -> Self {
        self.hotbar_slot = slot;
        self
    }

    pub fn with_container_id(mut self, id: i8) -> Self {
        self.container_id = id;
        self
    }
}
