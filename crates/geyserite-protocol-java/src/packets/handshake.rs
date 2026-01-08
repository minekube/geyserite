//! Handshake state packets
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/packet/handshake/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/handshake
//!
//! The handshake is the first packet sent and determines what state comes next.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::error::Result;
use crate::packet::{read_string, read_varint, write_string, write_varint};
use crate::registry::MinecraftPacket;

/// The intention/next state after handshake
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeIntent {
    /// Server status (server list ping)
    Status = 1,
    /// Login (join the server)
    Login = 2,
    /// Transfer (server transfer, 1.20.5+)
    Transfer = 3,
}

impl HandshakeIntent {
    /// Create from protocol value (1-based)
    pub fn from_protocol(value: i32) -> Option<Self> {
        match value {
            1 => Some(Self::Status),
            2 => Some(Self::Login),
            3 => Some(Self::Transfer),
            _ => None,
        }
    }

    /// Convert to protocol value (1-based)
    pub fn to_protocol(self) -> i32 {
        self as i32
    }
}

/// Client intention packet (handshake)
///
/// Ported from: ClientIntentionPacket.java
/// The first packet sent by the client to determine the connection's purpose.
#[derive(Debug, Clone)]
pub struct ClientIntentionPacket {
    /// Protocol version number
    pub protocol_version: i32,
    /// Server hostname
    pub hostname: String,
    /// Server port
    pub port: u16,
    /// Intended next state
    pub intent: HandshakeIntent,
}

impl ClientIntentionPacket {
    pub fn new(protocol_version: i32, hostname: String, port: u16, intent: HandshakeIntent) -> Self {
        Self {
            protocol_version,
            hostname,
            port,
            intent,
        }
    }

    /// Create a login handshake
    pub fn login(protocol_version: i32, hostname: String, port: u16) -> Self {
        Self::new(protocol_version, hostname, port, HandshakeIntent::Login)
    }

    /// Create a status handshake (server list ping)
    pub fn status(protocol_version: i32, hostname: String, port: u16) -> Self {
        Self::new(protocol_version, hostname, port, HandshakeIntent::Status)
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.protocol_version);
        write_string(buf, &self.hostname);
        buf.put_u16(self.port);
        write_varint(buf, self.intent.to_protocol());
    }
}

impl MinecraftPacket for ClientIntentionPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let protocol_version = read_varint(buf)?;
        let hostname = read_string(buf)?;
        let port = buf.get_u16();
        let intent_raw = read_varint(buf)?;
        let intent = HandshakeIntent::from_protocol(intent_raw)
            .unwrap_or(HandshakeIntent::Status);
        Ok(Self {
            protocol_version,
            hostname,
            port,
            intent,
        })
    }
}
