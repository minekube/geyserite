//! Network settings packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/NetworkSettingsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/NetworkSettingsPacket.java
//!
//! Packet ID: 143
//!
//! Sent by the server in response to RequestNetworkSettingsPacket.
//! Configures compression settings for the connection.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::ProtocolError;

/// Compression algorithm used for packet batches
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u16)]
pub enum PacketCompressionAlgorithm {
    /// ZLib compression (default, most compatible)
    #[default]
    ZLib = 0,
    /// Snappy compression (faster, less compression)
    Snappy = 1,
    /// No compression (0xFFFF)
    None = 0xFFFF,
}

impl From<u16> for PacketCompressionAlgorithm {
    fn from(value: u16) -> Self {
        match value {
            0 => PacketCompressionAlgorithm::ZLib,
            1 => PacketCompressionAlgorithm::Snappy,
            _ => PacketCompressionAlgorithm::None,
        }
    }
}

impl From<PacketCompressionAlgorithm> for u16 {
    fn from(value: PacketCompressionAlgorithm) -> Self {
        value as u16
    }
}

/// Packet ID: 143
///
/// Sent by the server to configure network settings.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/NetworkSettingsPacket.java
#[derive(Debug, Clone, Default)]
pub struct NetworkSettingsPacket {
    /// Compression threshold in bytes. Packets larger than this will be compressed.
    pub compression_threshold: u16,
    /// Compression algorithm to use
    pub compression_algorithm: PacketCompressionAlgorithm,
    /// Whether client throttling is enabled
    pub client_throttle_enabled: bool,
    /// Client throttle threshold
    pub client_throttle_threshold: u8,
    /// Client throttle scalar
    pub client_throttle_scalar: f32,
}

impl NetworkSettingsPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 143;

    /// Create a new NetworkSettingsPacket with default compression
    pub fn new_with_zlib(threshold: u16) -> Self {
        Self {
            compression_threshold: threshold,
            compression_algorithm: PacketCompressionAlgorithm::ZLib,
            client_throttle_enabled: false,
            client_throttle_threshold: 0,
            client_throttle_scalar: 0.0,
        }
    }
}

impl BedrockPacket for NetworkSettingsPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::NetworkSettings
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for NetworkSettingsPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.put_u16_le(self.compression_threshold);
        buf.put_u16_le(self.compression_algorithm as u16);
        buf.put_u8(self.client_throttle_enabled as u8);
        buf.put_u8(self.client_throttle_threshold);
        buf.put_f32_le(self.client_throttle_scalar);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 10 {
            return Err(ProtocolError::BufferUnderflow);
        }

        Ok(Self {
            compression_threshold: buf.get_u16_le(),
            compression_algorithm: PacketCompressionAlgorithm::from(buf.get_u16_le()),
            client_throttle_enabled: buf.get_u8() != 0,
            client_throttle_threshold: buf.get_u8(),
            client_throttle_scalar: buf.get_f32_le(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let original = NetworkSettingsPacket::new_with_zlib(512);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 554).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = NetworkSettingsPacket::deserialize(&mut read_buf, 554).unwrap();

        assert_eq!(decoded.compression_threshold, 512);
        assert_eq!(decoded.compression_algorithm, PacketCompressionAlgorithm::ZLib);
    }
}
