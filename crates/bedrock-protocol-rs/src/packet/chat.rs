//! A signed chat message
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ChatPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ChatPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct SignedChat {
    #[wire(MaxString<128>)]
    pub key_id: String,
    #[wire(MaxString<64>)]
    pub sender_id: String,
    #[wire(MaxString<64>)]
    pub message_id: String,
    #[wire(MaxString<512>)]
    pub scan_text: String,
    #[wire(MaxString<512>)]
    pub redacted_text: String,
    #[wire(MaxString<192>)]
    pub author_name: String,
    #[wire(MaxString<256>)]
    pub signature: String,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct ChatFormatting {
    #[wire(Opt<MaxString<64>>)]
    pub name_prefix: Option<String>,
    #[wire(Opt<MaxString<64>>)]
    pub name_postfix: Option<String>,
    #[wire(Opt<MaxString<64>>)]
    pub message_prefix: Option<String>,
    #[wire(Opt<MaxString<64>>)]
    pub message_postfix: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 361, internal = true)]
pub struct ChatPacket {
    pub signed_chat: SignedChat,
    #[wire(Opt<MaxString<128>>)]
    pub room_id: Option<String>,
    pub formatting: Option<ChatFormatting>,
}
