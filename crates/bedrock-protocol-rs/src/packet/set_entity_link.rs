//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetEntityLinkPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetEntityLinkPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum EntityLinkType {
        Remove = 0,
        Rider = 1,
        Passenger = 2,
    }
}

/// An entity that rides on another one
#[derive(Wire, Debug, Clone, Default, PartialEq)]
pub struct EntityLinkData {
    #[wire(VarLong)]
    pub from: i64,
    #[wire(VarLong)]
    pub to: i64,
    #[wire(U8)]
    pub link_type: EntityLinkType,
    pub immediate: bool,
    pub rider_initiated: bool,
    pub vehicle_angular_velocity: f32,
}

impl EntityLinkData {
    pub fn new(from: i64, to: i64, link_type: EntityLinkType) -> Self {
        Self { from, to, link_type, ..Self::default() }
    }
}

/// Puts an entity on another one, or takes it off
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 41, internal = true)]
pub struct SetEntityLinkPacket {
    pub entity_link: EntityLinkData,
}

impl SetEntityLinkPacket {
    pub fn new(entity_link: EntityLinkData) -> Self {
        Self { entity_link }
    }
}
