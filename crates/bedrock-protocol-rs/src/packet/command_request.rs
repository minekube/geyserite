//! The player enters a command
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CommandRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CommandRequestPacket.java

use bytes::{Bytes, BytesMut};
use uuid::Uuid;

use crate::types::ProtocolResult;
use crate::wire::prelude::*;
use crate::wire::Codec;

/// A text that Cloudburst always writes the same way, and doesn't look at
struct Player;
struct Latest;
macro_rules! fixed_text {
    ($($codec:ident $text:literal),*) => {$(
        impl Codec<()> for $codec {
            fn write(_: &(), buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
                String::from($text).write(buf, version)
            }
            fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<()> {
                String::read(buf, version).map(drop)
            }
        }
    )*};
}
fixed_text!(Player "player", Latest "latest");

#[derive(Debug, Clone, PartialEq, Eq, Wire)]
pub struct CommandOriginData {
    #[wire(Player)]
    pub origin: (),
    pub uuid: Uuid,
    pub request_id: String,
    pub player_id: i64,
}

impl Default for CommandOriginData {
    fn default() -> Self {
        Self { origin: (), uuid: Uuid::nil(), request_id: String::new(), player_id: -1 }
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 77, internal = true)]
pub struct CommandRequestPacket {
    #[wire(MaxString<1000>)]
    pub command: String,
    pub command_origin_data: CommandOriginData,
    pub internal: bool,
    #[wire(Latest)]
    pub version: (),
}
