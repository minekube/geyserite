//! Serverbound data store packet
//!
//! Applies a single update to the server data store from the client.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundDataStorePacket.java
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v898/serializer/ServerboundDataStoreSerializer_v898.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundDataStorePacket.java
//!
//! Packet ID: 332
//! Available since: v897

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{DataStoreUpdate, DataStoreValue, ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 332
///
/// Applies a single update to the server data store from the client.
/// Unlike ClientboundDataStorePacket, this only sends a single DataStoreUpdate.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundDataStorePacket.java
#[derive(Debug, Clone, Default)]
pub struct ServerboundDataStorePacket {
    /// The data store update to apply
    pub update: DataStoreUpdate,
}

impl ServerboundDataStorePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 332;

    /// Create a new packet with the given update
    pub fn new(update: DataStoreUpdate) -> Self {
        Self { update }
    }

    /// Create a new packet with all fields specified
    pub fn with_values(
        data_store_name: impl Into<String>,
        property: impl Into<String>,
        path: impl Into<String>,
        data: DataStoreValue,
        update_count: i32,
        path_update_count: i32,
    ) -> Self {
        Self {
            update: DataStoreUpdate {
                data_store_name: data_store_name.into(),
                property: property.into(),
                path: path.into(),
                data,
                update_count,
                path_update_count,
            },
        }
    }
}

impl VersionedPacket for ServerboundDataStorePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> {
        // Write update fields directly (not as a polymorphic action)
        buf.write_string(&self.update.data_store_name);
        buf.write_string(&self.update.property);
        buf.write_string(&self.update.path);

        // Write value with type prefix
        self.update.data.write_to(buf);

        // Write update count as little-endian i32
        buf.put_i32_le(self.update.update_count);

        // Write path update count (added in v924 - see ServerboundDataStoreSerializer_v924)
        buf.put_i32_le(self.update.path_update_count);

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, _version: i32) -> Result<Self, ProtocolError> {
        let data_store_name = buf.read_string_max(1000)?;
        let property = buf.read_string_max(1000)?;
        let path = buf.read_string_max(1000)?;

        // Read value with type prefix
        let data = DataStoreValue::read_from(buf)?;
        if matches!(&data, DataStoreValue::String(text) if text.len() > 5000) {
            return Err(ProtocolError::DeserializeError("the string of a data store is too long".into()));
        }

        // Read update count and path update count (path update count added in v924 -
        // see ServerboundDataStoreSerializer_v924)
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let update_count = buf.get_i32_le();
        let path_update_count = buf.get_i32_le();

        Ok(Self {
            update: DataStoreUpdate {
                data_store_name,
                property,
                path,
                data,
                update_count,
                path_update_count,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_with_double_roundtrip() {
        let original = ServerboundDataStorePacket::with_values(
            "game_data",
            "player_score",
            "/leaderboard/local",
            DataStoreValue::Double(12345.67),
            42,
            3,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerboundDataStorePacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.update.data_store_name, "game_data");
        assert_eq!(decoded.update.property, "player_score");
        assert_eq!(decoded.update.path, "/leaderboard/local");
        assert_eq!(decoded.update.data, DataStoreValue::Double(12345.67));
        assert_eq!(decoded.update.update_count, 42);
        assert_eq!(decoded.update.path_update_count, 3);
    }

    #[test]
    fn test_packet_with_boolean_roundtrip() {
        let original = ServerboundDataStorePacket::with_values(
            "settings",
            "enable_feature",
            "",
            DataStoreValue::Boolean(true),
            1,
            0,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerboundDataStorePacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.update.data_store_name, "settings");
        assert_eq!(decoded.update.property, "enable_feature");
        assert_eq!(decoded.update.path, "");
        assert_eq!(decoded.update.data, DataStoreValue::Boolean(true));
        assert_eq!(decoded.update.update_count, 1);
    }

    #[test]
    fn test_packet_with_string_roundtrip() {
        let original = ServerboundDataStorePacket::with_values(
            "profile",
            "username",
            "/display",
            DataStoreValue::String("Steve".to_string()),
            7,
            0,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerboundDataStorePacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.update.data_store_name, "profile");
        assert_eq!(decoded.update.property, "username");
        assert_eq!(decoded.update.path, "/display");
        assert_eq!(
            decoded.update.data,
            DataStoreValue::String("Steve".to_string())
        );
        assert_eq!(decoded.update.update_count, 7);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ServerboundDataStorePacket::packet_id(), 332);
        assert_eq!(ServerboundDataStorePacket::PACKET_ID, 332);
    }
}
