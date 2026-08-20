//! Clientbound data store packet
//!
//! Sends a list of data store properties from the server to the client.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundDataStorePacket.java
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v898/serializer/ClientboundDataStoreSerializer_v898.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundDataStorePacket.java
//!
//! Packet ID: 330
//! Available since: v897

use bytes::{Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{DataStoreActionType, ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 330
///
/// Sends a list of data store properties from the server to the client.
/// Used for synchronizing data store state between server and client.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundDataStorePacket.java
#[derive(Debug, Clone, Default)]
pub struct ClientboundDataStorePacket {
    /// List of data store updates/changes/removals
    pub updates: Vec<DataStoreActionType>,
}

impl ClientboundDataStorePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 330;

    /// Create a new empty packet
    pub fn new() -> Self {
        Self {
            updates: Vec::new(),
        }
    }

    /// Create a packet with the given updates
    pub fn with_updates(updates: Vec<DataStoreActionType>) -> Self {
        Self { updates }
    }
}

impl VersionedPacket for ClientboundDataStorePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> {
        // Write array length as unsigned varint
        buf.write_unsigned_var_int(self.updates.len() as u32);

        // Write each action
        for action in &self.updates {
            action.write_to(buf);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, _version: i32) -> Result<Self, ProtocolError> {
        // Read array length
        let count = buf.read_unsigned_var_int()? as usize;

        // Read each action
        let mut updates = Vec::with_capacity(count);
        for _ in 0..count {
            updates.push(DataStoreActionType::read_from(buf)?);
        }

        Ok(Self { updates })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        DataStoreChange, DataStoreDynamicValue, DataStoreRemoval, DataStoreUpdate, DataStoreValue,
    };

    #[test]
    fn test_empty_packet_roundtrip() {
        let original = ClientboundDataStorePacket::new();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ClientboundDataStorePacket::deserialize(&mut read_buf, 898).unwrap();

        assert!(decoded.updates.is_empty());
    }

    #[test]
    fn test_packet_with_updates_roundtrip() {
        let original = ClientboundDataStorePacket::with_updates(vec![
            DataStoreActionType::Update(DataStoreUpdate {
                data_store_name: "player".to_string(),
                property: "health".to_string(),
                path: "/stats".to_string(),
                data: DataStoreValue::Double(20.0),
                update_count: 1,
                path_update_count: 0,
            }),
            DataStoreActionType::Change(DataStoreChange {
                data_store_name: "world".to_string(),
                property: "time".to_string(),
                new_value: DataStoreDynamicValue::String("day".to_string()),
                update_count: 100,
            }),
            DataStoreActionType::Removal(DataStoreRemoval {
                data_store_name: "temp".to_string(),
            }),
        ]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ClientboundDataStorePacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.updates.len(), 3);

        // Check first update
        if let DataStoreActionType::Update(update) = &decoded.updates[0] {
            assert_eq!(update.data_store_name, "player");
            assert_eq!(update.property, "health");
            assert_eq!(update.path, "/stats");
            assert_eq!(update.data, DataStoreValue::Double(20.0));
            assert_eq!(update.update_count, 1);
            assert_eq!(update.path_update_count, 0);
        } else {
            panic!("Expected Update action");
        }

        // Check second change
        if let DataStoreActionType::Change(change) = &decoded.updates[1] {
            assert_eq!(change.data_store_name, "world");
            assert_eq!(change.property, "time");
            assert_eq!(
                change.new_value,
                DataStoreDynamicValue::String("day".to_string())
            );
            assert_eq!(change.update_count, 100);
        } else {
            panic!("Expected Change action");
        }

        // Check third removal
        if let DataStoreActionType::Removal(removal) = &decoded.updates[2] {
            assert_eq!(removal.data_store_name, "temp");
        } else {
            panic!("Expected Removal action");
        }
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ClientboundDataStorePacket::packet_id(), 330);
        assert_eq!(ClientboundDataStorePacket::PACKET_ID, 330);
    }
}
