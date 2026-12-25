//! The health of the player and what hurt them
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetHealthPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetHealthPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/HurtArmorPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/HurtArmorPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetLastHurtByPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetLastHurtByPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 42, internal = true)]
pub struct SetHealthPacket {
    pub health: i32,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 38, internal = true)]
pub struct HurtArmorPacket {
    pub cause: i32,
    pub damage: i32,
    /// A bit for every slot
    #[wire(VarUlong)]
    pub armor_slots: u64,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 96, internal = true)]
pub struct SetLastHurtByPacket {
    pub entity_type_id: i32,
}
