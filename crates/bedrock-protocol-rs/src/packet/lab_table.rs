//! The lab table of the Education Edition
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LabTablePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LabTablePacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum LabTableType {
        StartCombine = 0,
        StartReaction = 1,
        Reset = 2,
    }
}

wire_enum! {
    pub enum LabTableReactionType {
        None = 0,
        IceBomb = 1,
        Bleach = 2,
        ElephantToothpaste = 3,
        Fertilizer = 4,
        HeatBlock = 5,
        MagnesiumSalts = 6,
        MiscFire = 7,
        MiscExplosion = 8,
        MiscLaval = 9,
        MiscMystical = 10,
        MiscSmoke = 11,
        MiscLargeSmoke = 12,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 109, internal = true)]
pub struct LabTablePacket {
    #[wire(U8)]
    pub table_type: LabTableType,
    pub position: Vector3i,
    #[wire(U8)]
    pub reaction_type: LabTableReactionType,
}
