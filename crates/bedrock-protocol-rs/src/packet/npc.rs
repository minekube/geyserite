//! The dialogue of a non-player character
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/NpcRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/NpcRequestPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/NpcDialoguePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/NpcDialoguePacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum NpcRequestType {
        SetAction = 0,
        ExecuteCommandAction = 1,
        ExecuteClosingCommands = 2,
        SetName = 3,
        SetSkin = 4,
        SetInteractionText = 5,
        ExecuteOpeningCommands = 6,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 98, internal = true)]
pub struct NpcRequestPacket {
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    #[wire(U8)]
    pub request_type: NpcRequestType,
    pub command: String,
    pub action_type: u8,
    pub scene_name: String,
}

wire_enum! {
    pub enum NpcDialogueAction {
        Open = 0,
        Close = 1,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 169, internal = true)]
pub struct NpcDialoguePacket {
    pub unique_entity_id: i64,
    #[wire(VarInt)]
    pub action: NpcDialogueAction,
    pub dialogue: String,
    pub scene_name: String,
    pub npc_name: String,
    pub action_json: String,
}
