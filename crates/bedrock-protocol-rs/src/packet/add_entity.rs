//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AddEntityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AddEntityPacket.java

use crate::wire::prelude::*;
use crate::packet::set_entity_link::EntityLinkData;
use crate::types::EntityDataMap;

/// An attribute of a new entity. Unlike in `UpdateAttributesPacket` the value is in the middle.
#[derive(Wire, Debug, Clone, Default, PartialEq)]
pub struct SimpleAttributeData {
    pub name: String,
    pub minimum: f32,
    pub value: f32,
    pub maximum: f32,
}

impl SimpleAttributeData {
    pub fn new(name: impl Into<String>, minimum: f32, maximum: f32, value: f32) -> Self {
        Self { name: name.into(), minimum, value, maximum }
    }
}

#[derive(Wire, Debug, Clone, Default, PartialEq)]
pub struct EntityIntProperty {
    #[wire(VarUint)]
    pub index: u32,
    pub value: i32,
}

#[derive(Wire, Debug, Clone, Default, PartialEq)]
pub struct EntityFloatProperty {
    #[wire(VarUint)]
    pub index: u32,
    pub value: f32,
}

/// The values of the properties that were defined with `SyncEntityPropertyPacket`
#[derive(Wire, Debug, Clone, Default, PartialEq)]
pub struct EntityProperties {
    pub int_properties: Vec<EntityIntProperty>,
    pub float_properties: Vec<EntityFloatProperty>,
}

wire_enum! {
    pub enum PassengerEmoteType {
        Standing = 0,
        Riding = 1,
        Laying = 2,
    }
}

/// How an entity sits on a block
#[derive(Wire, Debug, Clone, Default, PartialEq)]
pub struct PassengerOfBlockArguments {
    pub block_pos: Vector3i,
    pub offset: Vector3f,
    pub rotation: f32,
    pub rotation_limit: f32,
    #[wire(U8)]
    pub emote_type: PassengerEmoteType,
    #[since(2259)]
    pub block_type: i64,
    #[since(2259)]
    pub pack_id: uuid::Uuid,
}

/// Spawns an entity that is not a player, an item or a painting
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 13, internal = true)]
pub struct AddEntityPacket {
    #[wire(VarLong)]
    pub unique_entity_id: i64,
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    pub identifier: String,
    pub position: (f32, f32, f32),
    pub motion: (f32, f32, f32),
    pub rotation: (f32, f32),
    pub head_rotation: f32,
    pub body_rotation: f32,
    pub attributes: Vec<SimpleAttributeData>,
    pub metadata: EntityDataMap,
    pub properties: EntityProperties,
    pub entity_links: Vec<EntityLinkData>,
    #[since(2225)]
    pub passenger_of_block_arguments: Option<PassengerOfBlockArguments>,
}

impl AddEntityPacket {
    pub fn new(unique_entity_id: i64, runtime_entity_id: u64, identifier: impl Into<String>) -> Self {
        Self { unique_entity_id, runtime_entity_id, identifier: identifier.into(), ..Self::default() }
    }

    pub fn with_position(mut self, x: f32, y: f32, z: f32) -> Self {
        self.position = (x, y, z);
        self
    }
}
