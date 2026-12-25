//! Packets of the status state, the ping of the server list
//!
//! Ported from:
//! - org/geysermc/mcprotocollib/protocol/packet/status/clientbound/ClientboundStatusResponsePacket.java
//! - org/geysermc/mcprotocollib/protocol/packet/status/serverbound/ServerboundStatusRequestPacket.java
//! - org/geysermc/mcprotocollib/protocol/packet/ping/clientbound/ClientboundPongResponsePacket.java
//! - org/geysermc/mcprotocollib/protocol/packet/ping/serverbound/ServerboundPingRequestPacket.java

use bytes::{Bytes, BytesMut};

use super::wire::{packet, Long};
use crate::error::{JavaProtocolError, Result};
use crate::packet::{read_string, write_string};
use crate::registry::MinecraftPacket;

packet! {
    /// Asks for the status of the server
    struct ServerboundStatusRequestPacket {}

    /// Asks the server to send `ping_time` back
    struct ServerboundPingRequestPacket { ping_time: Long }

    /// The answer to `ServerboundPingRequestPacket`
    struct ClientboundPongResponsePacket { ping_time: Long }
}

/// The status of the server: description, players, version and icon
#[derive(Debug, Clone)]
pub struct ClientboundStatusResponsePacket {
    pub data: serde_json::Map<String, serde_json::Value>,
}

impl MinecraftPacket for ClientboundStatusResponsePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(
            buf,
            &serde_json::Value::Object(self.data.clone()).to_string(),
        );
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let data = serde_json::from_str(&read_string(buf)?)
            .map_err(|e| JavaProtocolError::Decoding(format!("Invalid server status: {e}")))?;
        Ok(Self { data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packets::exact;

    #[test]
    fn status_packets() {
        exact::packet::<ServerboundStatusRequestPacket>(&[]);
        let ping: ServerboundPingRequestPacket = exact::packet(&[0, 0, 0, 0, 0, 0, 1, 2]);
        assert_eq!(ping.ping_time, 258);
        let pong: ClientboundPongResponsePacket = exact::packet(&[0xFF; 8]);
        assert_eq!(pong.ping_time, -1);
        let status: ClientboundStatusResponsePacket = exact::packet(b"\x07{\"a\":1}");
        assert_eq!(status.data["a"], 1);
        exact::fails::<ClientboundStatusResponsePacket>(b"\x02[]");
    }
}
