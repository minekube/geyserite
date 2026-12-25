//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MobArmorEquipmentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MobArmorEquipmentPacket.java

use crate::wire::prelude::*;
use crate::types::ItemData;

/// The armor that an entity wears
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 32, internal = true)]
pub struct MobArmorEquipmentPacket {
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    #[wire(StackSince<1001>)]
    pub helmet: ItemData,
    #[wire(StackSince<1001>)]
    pub chestplate: ItemData,
    #[wire(StackSince<1001>)]
    pub leggings: ItemData,
    #[wire(StackSince<1001>)]
    pub boots: ItemData,
    #[wire(StackSince<1001>)]
    pub body: ItemData,
}

impl MobArmorEquipmentPacket {
    pub fn new(runtime_entity_id: u64) -> Self {
        Self { runtime_entity_id, ..Self::default() }
    }

    pub fn with_helmet(mut self, helmet: ItemData) -> Self {
        self.helmet = helmet;
        self
    }

    pub fn with_chestplate(mut self, chestplate: ItemData) -> Self {
        self.chestplate = chestplate;
        self
    }

    pub fn with_leggings(mut self, leggings: ItemData) -> Self {
        self.leggings = leggings;
        self
    }

    pub fn with_boots(mut self, boots: ItemData) -> Self {
        self.boots = boots;
        self
    }

    pub fn with_body(mut self, body: ItemData) -> Self {
        self.body = body;
        self
    }
}
