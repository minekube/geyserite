//! The player wants to fly or to lose another ability
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/RequestAbilityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RequestAbilityPacket.java

use super::update_abilities::Ability;
use crate::wire::prelude::*;

wire_enum! {
    pub enum RequestedAbilityType {
        None = 0,
        Boolean = 1,
        Float = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 184, internal = true)]
pub struct RequestAbilityPacket {
    #[wire(VarInt)]
    pub ability: Ability,
    #[wire(U8)]
    pub value_type: RequestedAbilityType,
    pub bool_value: bool,
    pub float_value: f32,
}
