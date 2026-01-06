//! Set time packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetTimePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetTimePacket.java
//!
//! Packet ID: 10

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 10
///
/// Sent by the server to set the current time of day.
/// The time value is in ticks (20 ticks = 1 second).
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetTimePacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 10, internal = true)]
pub struct SetTimePacket {
    /// Current time in ticks (0-24000 for day cycle)
    /// i32 uses VarInt encoding by default
    pub time: i32,
}

impl SetTimePacket {
    /// Create a new SetTimePacket
    pub fn new(time: i32) -> Self {
        Self { time }
    }

    /// Set time to sunrise (0 ticks)
    pub fn sunrise() -> Self {
        Self::new(0)
    }

    /// Set time to noon (6000 ticks)
    pub fn noon() -> Self {
        Self::new(6000)
    }

    /// Set time to sunset (12000 ticks)
    pub fn sunset() -> Self {
        Self::new(12000)
    }

    /// Set time to midnight (18000 ticks)
    pub fn midnight() -> Self {
        Self::new(18000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_set_time_roundtrip() {
        let original = SetTimePacket::noon();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetTimePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.time, 6000);
    }

    #[test]
    fn test_set_time_negative() {
        // Negative values are valid (used for counting down)
        let original = SetTimePacket::new(-1000);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetTimePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.time, -1000);
    }
}
