//! Reads the packets of the Java server
//!
//! Ported from: org/geysermc/mcprotocollib/network/netty/PacketCodec.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/network/netty/PacketCodec.java

use bytes::Bytes;
use geyserite_protocol_java::memory;
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::JavaProtocolError;

use crate::session::event_loop::settle_place;

/// A packet that needs more memory than this only gets it after the one of another player is done. The most is
/// [`memory::MAX_PACKET_MEMORY`], which is too much for everybody at the same time. Normal packets never wait.
const MUCH_MEMORY: usize = 2 << 20;

#[derive(Debug, thiserror::Error)]
pub enum JavaPacketError {
    #[error(transparent)]
    Invalid(#[from] JavaProtocolError),
    /// Something in it is not what we think it is
    #[error("Packet \"{packet}\" not fully read, {unread} bytes are left.")]
    NotFullyRead { packet: &'static str, unread: usize },
}

/// Reads a packet that has nothing after it. If it needs much memory and another player has the place for that, this
/// unwinds, and the packet has another turn later.
pub fn read<P: MinecraftPacket>(data: &mut Bytes) -> Result<P, JavaPacketError> {
    let start = data.clone();
    let packet = memory::limited_to(MUCH_MEMORY, || P::deserialize(data));
    settle_place(packet.is_none());
    let packet = packet.unwrap_or_else(|| {
        *data = start;
        memory::limited(|| P::deserialize(data))
    })?;
    if data.is_empty() {
        return Ok(packet);
    }
    let name = std::any::type_name::<P>();
    let packet = name.rsplit_once("::").map_or(name, |(_, name)| name);
    Err(JavaPacketError::NotFullyRead { packet, unread: data.len() })
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::packets::clientbound::ClientboundPingPacket;

    use super::*;

    #[test]
    fn a_packet_ends_where_we_think_it_does() {
        assert_eq!(read::<ClientboundPingPacket>(&mut Bytes::from_static(&[0, 0, 0, 7])).unwrap().id, 7);
        assert!(read::<ClientboundPingPacket>(&mut Bytes::from_static(&[0, 0, 0])).is_err());
        let error = read::<ClientboundPingPacket>(&mut Bytes::from_static(&[0, 0, 0, 7, 1])).unwrap_err();
        assert_eq!(error.to_string(), "Packet \"ClientboundPingPacket\" not fully read, 1 bytes are left.");
    }
}
