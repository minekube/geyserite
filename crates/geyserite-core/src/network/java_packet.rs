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

/// The bytes of a packet, in case it has to be read once more
///
/// To clone `Bytes` that nobody else has allocates, and with 100 players among many mobs 300,000 packets
/// come every second. Nearly all of them only have a few bytes, so those are copied to the stack instead.
pub enum Start {
    Small { bytes: [u8; Self::SMALL], length: u8 },
    Shared(Bytes),
}

impl Start {
    /// With this, both take 64 bytes together with their kind
    const SMALL: usize = 62;

    pub fn of(data: &Bytes) -> Self {
        if data.len() > Self::SMALL {
            return Self::Shared(data.clone());
        }
        let mut bytes = [0; Self::SMALL];
        bytes[..data.len()].copy_from_slice(data);
        Self::Small { bytes, length: data.len() as u8 }
    }

    pub fn bytes(&self) -> Bytes {
        match self {
            Self::Small { bytes, length } => Bytes::copy_from_slice(&bytes[..usize::from(*length)]),
            Self::Shared(data) => data.clone(),
        }
    }
}

/// Reads a packet that has nothing after it. If it needs much memory and another player has the place for that, this
/// unwinds, and the packet has another turn later.
pub fn read<P: MinecraftPacket>(data: &mut Bytes) -> Result<P, JavaPacketError> {
    let start = Start::of(data);
    let packet = memory::limited_to(MUCH_MEMORY, || P::deserialize(data));
    settle_place(packet.is_none());
    let packet = packet.unwrap_or_else(|| {
        *data = start.bytes();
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
    fn a_packet_is_the_same_when_it_is_read_again() {
        for length in [0, 1, 61, 62, 63, 5000] {
            let data = Bytes::from((0..length).map(|index| index as u8).collect::<Vec<_>>());
            let allocated = crate::test_allocator::allocations(|| _ = Start::of(&data));
            assert_eq!(allocated, usize::from(length > 62), "{length}");
            assert_eq!(Start::of(&data).bytes(), data);
        }
    }

    #[test]
    fn a_packet_ends_where_we_think_it_does() {
        assert_eq!(read::<ClientboundPingPacket>(&mut Bytes::from_static(&[0, 0, 0, 7])).unwrap().id, 7);
        assert!(read::<ClientboundPingPacket>(&mut Bytes::from_static(&[0, 0, 0])).is_err());
        let error = read::<ClientboundPingPacket>(&mut Bytes::from_static(&[0, 0, 0, 7, 1])).unwrap_err();
        assert_eq!(error.to_string(), "Packet \"ClientboundPingPacket\" not fully read, 1 bytes are left.");
    }
}
