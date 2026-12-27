//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetEntityDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetEntityDataPacket.java

use crate::packet::add_entity::EntityProperties;
use crate::types::EntityDataMap;
use crate::wire::prelude::*;

/// Changes the metadata and the properties of an entity
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 39, internal = true)]
pub struct SetEntityDataPacket {
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    pub metadata: EntityDataMap,
    pub properties: EntityProperties,
    #[wire(VarUlong)]
    pub tick: u64,
}

impl SetEntityDataPacket {
    pub fn new(runtime_entity_id: u64) -> Self {
        Self { runtime_entity_id, ..Self::default() }
    }

    pub fn with_metadata(mut self, metadata: EntityDataMap) -> Self {
        self.metadata = metadata;
        self
    }

    pub fn with_tick(mut self, tick: u64) -> Self {
        self.tick = tick;
        self
    }
}
