//! The packets with which a server asks a party to follow a player
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SendPartyDestinationCookiePacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PartyDestinationCookieResponsePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet

use bytes::{Bytes, BytesMut};

use crate::types::{ProtocolError, ProtocolResult};
use crate::wire::prelude::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PartyDestinationIntent {
    #[default]
    Notify,
    OptIn,
    OptOut,
}

impl Wire for PartyDestinationIntent {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let name = match self {
            Self::Notify => "notify",
            Self::OptIn => "optin",
            Self::OptOut => "optout",
        };
        name.to_string().write(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        match String::read(buf, version)?.as_str() {
            "notify" => Ok(Self::Notify),
            "optin" => Ok(Self::OptIn),
            "optout" => Ok(Self::OptOut),
            name => Err(ProtocolError::DeserializeError(format!("unknown party destination intent {name:?}"))),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 349, internal = true)]
pub struct SendPartyDestinationCookiePacket {
    pub cookie: String,
    pub intent: PartyDestinationIntent,
    pub destination_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 350, internal = true)]
pub struct PartyDestinationCookieResponsePacket {
    #[wire(MaxString<2048>)]
    pub cookie: String,
    pub accepted: bool,
}
