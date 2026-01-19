//! Container set data packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ContainerSetDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ContainerSetDataPacket.java
//!
//! Packet ID: 51
//!
//! Sent by the server to update container properties like furnace progress or brewing stand fuel.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Container property IDs for furnaces
pub mod furnace {
    pub const TICK_COUNT: i32 = 0;
    pub const LIT_TIME: i32 = 1;
    pub const LIT_DURATION: i32 = 2;
    pub const STORED_XP: i32 = 3;
    pub const FUEL_AUX: i32 = 4;
}

/// Container property IDs for brewing stands
pub mod brewing_stand {
    pub const BREW_TIME: i32 = 0;
    pub const FUEL_AMOUNT: i32 = 1;
    pub const FUEL_TOTAL: i32 = 2;
}

/// Packet ID: 51
///
/// Sent by the server to update container data/properties.
/// Used for furnace progress, brewing stand state, etc.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ContainerSetDataPacket.java
#[derive(Debug, Clone, Default)]
pub struct ContainerSetDataPacket {
    /// Container window ID
    pub window_id: i8,
    /// Property ID (container-specific)
    pub property: i32,
    /// Property value
    pub value: i32,
}

impl ContainerSetDataPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 51;

    /// Create a new container set data packet
    pub fn new(window_id: i8, property: i32, value: i32) -> Self {
        Self {
            window_id,
            property,
            value,
        }
    }

    /// Create a furnace tick count update
    pub fn furnace_tick_count(window_id: i8, ticks: i32) -> Self {
        Self::new(window_id, furnace::TICK_COUNT, ticks)
    }

    /// Create a furnace lit time update
    pub fn furnace_lit_time(window_id: i8, time: i32) -> Self {
        Self::new(window_id, furnace::LIT_TIME, time)
    }

    /// Create a furnace lit duration update
    pub fn furnace_lit_duration(window_id: i8, duration: i32) -> Self {
        Self::new(window_id, furnace::LIT_DURATION, duration)
    }

    /// Create a brewing stand brew time update
    pub fn brewing_brew_time(window_id: i8, time: i32) -> Self {
        Self::new(window_id, brewing_stand::BREW_TIME, time)
    }

    /// Create a brewing stand fuel amount update
    pub fn brewing_fuel_amount(window_id: i8, amount: i32) -> Self {
        Self::new(window_id, brewing_stand::FUEL_AMOUNT, amount)
    }
}

impl VersionedPacket for ContainerSetDataPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.put_i8(self.window_id);
        buf.write_var_int(self.property);
        buf.write_var_int(self.value);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let window_id = buf.get_i8();
        let property = buf.read_var_int()?;
        let value = buf.read_var_int()?;
        Ok(Self {
            window_id,
            property,
            value,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let original = ContainerSetDataPacket::new(1, 2, 100);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ContainerSetDataPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.window_id, 1);
        assert_eq!(decoded.property, 2);
        assert_eq!(decoded.value, 100);
    }

    #[test]
    fn test_furnace_helpers() {
        let packet = ContainerSetDataPacket::furnace_tick_count(5, 200);
        assert_eq!(packet.window_id, 5);
        assert_eq!(packet.property, furnace::TICK_COUNT);
        assert_eq!(packet.value, 200);
    }

    #[test]
    fn test_brewing_helpers() {
        let packet = ContainerSetDataPacket::brewing_brew_time(3, 400);
        assert_eq!(packet.window_id, 3);
        assert_eq!(packet.property, brewing_stand::BREW_TIME);
        assert_eq!(packet.value, 400);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ContainerSetDataPacket::packet_id(), 51);
        assert_eq!(ContainerSetDataPacket::PACKET_ID, 51);
    }
}
