//! Container registry cleanup packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ContainerRegistryCleanupPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ContainerRegistryCleanupPacket.java
//!
//! Serializers: v729 (first introduced)
//!
//! Packet ID: 319
//!
//! Tier 2 packet: List of FullContainerName to cleanup.
//!
//! This packet is sent to cleanup container registries on the client.
//! Only available in v729+.

use bytes::{Bytes, BytesMut};

use crate::packet::inventory_content::FullContainerName;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 319
///
/// Sent to cleanup container registries on the client.
///
/// ## Version History
/// - v729: First introduced
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ContainerRegistryCleanupPacket.java
#[derive(Debug, Clone, Default)]
pub struct ContainerRegistryCleanupPacket {
    /// List of full container names to cleanup
    pub containers: Vec<FullContainerName>,
}

impl ContainerRegistryCleanupPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 319;

    /// Create a new empty ContainerRegistryCleanupPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with containers
    pub fn with_containers(containers: Vec<FullContainerName>) -> Self {
        Self { containers }
    }
}

impl BedrockPacket for ContainerRegistryCleanupPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // Not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ContainerRegistryCleanupPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Write array length
        buf.write_unsigned_var_int(self.containers.len() as u32);

        // Write each container name
        for container in &self.containers {
            container.serialize(buf);
        }

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Read array length
        let count = buf.read_unsigned_var_int()? as usize;

        // Read each container name
        let mut containers = Vec::with_capacity(count);
        for _ in 0..count {
            containers.push(FullContainerName::deserialize(buf)?);
        }

        Ok(Self { containers })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::inventory_content::ContainerSlotType;

    #[test]
    fn test_roundtrip_empty() {
        let packet = ContainerRegistryCleanupPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 729).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ContainerRegistryCleanupPacket::deserialize(&mut read_buf, 729).unwrap();

        assert!(decoded.containers.is_empty());
    }

    #[test]
    fn test_roundtrip_with_containers() {
        let packet = ContainerRegistryCleanupPacket::with_containers(vec![
            FullContainerName::new(ContainerSlotType::Inventory),
            FullContainerName::with_dynamic_id(ContainerSlotType::Hotbar, 42),
            FullContainerName::new(ContainerSlotType::Offhand),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 729).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ContainerRegistryCleanupPacket::deserialize(&mut read_buf, 729).unwrap();

        assert_eq!(decoded.containers.len(), 3);
        assert_eq!(decoded.containers[0].container, ContainerSlotType::Inventory);
        assert_eq!(decoded.containers[0].dynamic_id, None);
        assert_eq!(decoded.containers[1].container, ContainerSlotType::Hotbar);
        assert_eq!(decoded.containers[1].dynamic_id, Some(42));
        assert_eq!(decoded.containers[2].container, ContainerSlotType::Offhand);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ContainerRegistryCleanupPacket::PACKET_ID, 319);
        assert_eq!(ContainerRegistryCleanupPacket::packet_id(), 319);
    }
}
