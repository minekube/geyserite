//! An entity sits on a block
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetPassengerOfBlockPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetPassengerOfBlockPacket.java

use super::add_entity::PassengerOfBlockArguments;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 357, internal = true)]
pub struct SetPassengerOfBlockPacket {
    #[wire(VarLong)]
    pub entity_unique_id: i64,
    pub data: Option<PassengerOfBlockArguments>,
}
