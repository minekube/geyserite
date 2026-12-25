//! A jukebox started to play
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/RecordStartedPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RecordStartedPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 352, internal = true)]
pub struct RecordStartedPacket {
    pub block_pos: Vector3i,
    pub server_sound_handle: i64,
}
