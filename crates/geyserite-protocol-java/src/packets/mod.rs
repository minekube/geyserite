//! Java Edition packet definitions
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/packet/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet
//!
//! Packets are organized by protocol state and direction:
//! - clientbound: Server → Client (Game state)
//! - serverbound: Client → Server (Game state)
//! - login: Login state packets
//! - handshake: Handshake state packets
//! - status: Status state packets
//! - plain: Game and configuration packets that are just a row of fields
//! - debug: Packets for the debug renderers

pub mod common;
pub mod clientbound;
pub mod serverbound;
pub mod login;
pub mod handshake;
pub mod status;
pub mod plain;
pub mod debug;
pub mod wire;
#[cfg(test)]
mod byte_tests;

pub use common::*;
pub use clientbound::*;
pub use serverbound::*;
pub use login::*;
pub use handshake::*;
pub use status::*;
pub use plain::*;
pub use debug::*;

/// Helpers for tests with bytes that were written by hand from the Java packets
#[cfg(test)]
pub(crate) mod exact {
    use bytes::{Bytes, BytesMut};

    use crate::registry::MinecraftPacket;

    /// `BlockPos { x: 1, y: 2, z: 3 }`
    pub const POS: [u8; 8] = [0, 0, 0, 0x40, 0, 0, 0x30, 2];

    /// The text component "a"
    pub const TEXT: [u8; 4] = [8, 0, 1, b'a'];

    /// Reads the packet, which must use all bytes and write the same ones again. With any byte
    /// missing at the end it must fail.
    #[track_caller]
    pub fn packet<T: MinecraftPacket>(bytes: &[u8]) -> T {
        for length in 0..bytes.len() {
            let result = T::deserialize(&mut Bytes::copy_from_slice(&bytes[..length]));
            assert!(result.is_err(), "readable with only {length} of {} bytes", bytes.len());
        }
        let mut buf = Bytes::copy_from_slice(bytes);
        let packet = T::deserialize(&mut buf).unwrap();
        assert!(buf.is_empty(), "{} bytes were not read", buf.len());
        let mut written = BytesMut::new();
        packet.serialize(&mut written);
        assert_eq!(&written[..], bytes);
        packet
    }

    #[track_caller]
    pub fn fails<T: MinecraftPacket>(bytes: &[u8]) {
        assert!(T::deserialize(&mut Bytes::copy_from_slice(bytes)).is_err());
    }
}
