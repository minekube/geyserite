//! BedrockCodec - Version-specific codec with packet definitions
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/BedrockCodec.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/BedrockCodec.java

use bytes::{Bytes, BytesMut};
use std::any::TypeId;
use std::collections::HashMap;
use std::sync::Arc;

use super::{BedrockCodecHelper, BedrockPacketSerializer};
use crate::packet::BedrockPacket;
use crate::types::{ProtocolError, ProtocolResult};

/// Who receives this packet
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketRecipient {
    /// Only sent to server
    Server,
    /// Only sent to client
    Client,
    /// Can be sent to both
    Both,
}

/// Definition for a registered packet
#[derive(Clone)]
pub struct PacketDefinition {
    /// Packet ID on the wire
    pub id: u32,
    /// Who receives this packet
    pub recipient: PacketRecipient,
    /// Factory to create packet instances
    factory: Arc<dyn Fn() -> Box<dyn BedrockPacket> + Send + Sync>,
    /// Serializer for this packet
    serializer: Arc<dyn BedrockPacketSerializer + Send + Sync>,
}

impl std::fmt::Debug for PacketDefinition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PacketDefinition")
            .field("id", &self.id)
            .field("recipient", &self.recipient)
            .finish()
    }
}

/// Immutable codec for a specific protocol version
///
/// Contains all packet definitions and serializers for that version.
/// Use `to_builder()` to create a modified version.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/codec/BedrockCodec.java
#[derive(Clone)]
pub struct BedrockCodec {
    protocol_version: i32,
    minecraft_version: String,
    raknet_protocol_version: i32,
    /// Packets indexed by ID for fast lookup
    packets_by_id: Vec<Option<PacketDefinition>>,
    /// Packets indexed by TypeId for encoding
    packets_by_type: HashMap<TypeId, PacketDefinition>,
    /// Helper factory
    helper_factory: Arc<dyn Fn() -> BedrockCodecHelper + Send + Sync>,
}

impl std::fmt::Debug for BedrockCodec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BedrockCodec")
            .field("protocol_version", &self.protocol_version)
            .field("minecraft_version", &self.minecraft_version)
            .field("packet_count", &self.packets_by_type.len())
            .finish()
    }
}

impl BedrockCodec {
    /// Create a new empty builder
    pub fn builder() -> BedrockCodecBuilder {
        BedrockCodecBuilder::new()
    }

    /// Create a builder from this codec (for version inheritance)
    pub fn to_builder(&self) -> BedrockCodecBuilder {
        BedrockCodecBuilder {
            protocol_version: self.protocol_version,
            minecraft_version: self.minecraft_version.clone(),
            raknet_protocol_version: self.raknet_protocol_version,
            packets: self.packets_by_type.clone(),
            helper_factory: Some(self.helper_factory.clone()),
        }
    }

    /// Create a builder inheriting from this codec with a new version
    ///
    /// This is the primary method for version inheritance:
    /// ```ignore
    /// let v859 = BedrockCodec::from_base(&v844, 859)
    ///     .minecraft_version("1.21.120")
    ///     .update_serializer::<AnimatePacket, _>(AnimateSerializer_v859)
    ///     .build();
    /// ```
    pub fn from_base(base: &BedrockCodec, protocol_version: i32) -> BedrockCodecBuilder {
        let mut builder = base.to_builder();
        builder.protocol_version = protocol_version;
        builder
    }

    /// Get the protocol version number
    pub fn protocol_version(&self) -> i32 {
        self.protocol_version
    }

    /// Get the Minecraft version string
    pub fn minecraft_version(&self) -> &str {
        &self.minecraft_version
    }

    /// Get the RakNet protocol version
    pub fn raknet_protocol_version(&self) -> i32 {
        self.raknet_protocol_version
    }

    /// Create a codec helper with this codec's protocol version
    pub fn create_helper(&self) -> BedrockCodecHelper {
        let mut helper = (self.helper_factory)();
        helper.set_protocol_version(self.protocol_version);
        helper
    }

    /// Try to decode a packet from bytes
    pub fn try_decode(
        &self,
        helper: &mut BedrockCodecHelper,
        buf: &mut Bytes,
        id: u32,
    ) -> ProtocolResult<Box<dyn BedrockPacket>> {
        let definition = self
            .get_packet_definition_by_id(id)
            .ok_or(ProtocolError::UnknownPacket(id))?;

        let mut packet = (definition.factory)();
        definition.serializer.deserialize(buf, helper, &mut *packet)?;

        Ok(packet)
    }

    /// Try to encode a packet to bytes
    pub fn try_encode<P: BedrockPacket + 'static>(
        &self,
        helper: &mut BedrockCodecHelper,
        buf: &mut BytesMut,
        packet: &P,
    ) -> ProtocolResult<()> {
        let definition = self
            .get_packet_definition::<P>()
            .ok_or_else(|| ProtocolError::SerializeError("Packet not registered".to_string()))?;

        definition.serializer.serialize(buf, helper, packet)?;

        Ok(())
    }

    /// Get the packet ID for a packet type
    pub fn get_packet_id<P: BedrockPacket + 'static>(&self) -> Option<u32> {
        self.get_packet_definition::<P>().map(|d| d.id)
    }

    /// Get packet definition by type
    pub fn get_packet_definition<P: BedrockPacket + 'static>(&self) -> Option<&PacketDefinition> {
        self.packets_by_type.get(&TypeId::of::<P>())
    }

    /// Get packet definition by ID
    pub fn get_packet_definition_by_id(&self, id: u32) -> Option<&PacketDefinition> {
        self.packets_by_id.get(id as usize).and_then(|p| p.as_ref())
    }
}

/// Builder for creating BedrockCodec instances
///
/// Ported from: org/cloudburstmc/protocol/bedrock/codec/BedrockCodec.Builder
pub struct BedrockCodecBuilder {
    protocol_version: i32,
    minecraft_version: String,
    raknet_protocol_version: i32,
    packets: HashMap<TypeId, PacketDefinition>,
    helper_factory: Option<Arc<dyn Fn() -> BedrockCodecHelper + Send + Sync>>,
}

impl BedrockCodecBuilder {
    /// Create a new empty builder
    pub fn new() -> Self {
        Self {
            protocol_version: -1,
            minecraft_version: String::new(),
            raknet_protocol_version: 10,
            packets: HashMap::new(),
            helper_factory: None,
        }
    }

    /// Set the protocol version
    pub fn protocol_version(mut self, version: i32) -> Self {
        self.protocol_version = version;
        self
    }

    /// Set the Minecraft version string
    pub fn minecraft_version(mut self, version: impl Into<String>) -> Self {
        self.minecraft_version = version.into();
        self
    }

    /// Set the RakNet protocol version
    pub fn raknet_protocol_version(mut self, version: i32) -> Self {
        self.raknet_protocol_version = version;
        self
    }

    /// Set the helper factory
    pub fn helper<F>(mut self, factory: F) -> Self
    where
        F: Fn() -> BedrockCodecHelper + Send + Sync + 'static,
    {
        self.helper_factory = Some(Arc::new(factory));
        self
    }

    /// Register a new packet
    ///
    /// # Arguments
    /// * `id` - The packet ID on the wire
    /// * `recipient` - Who receives this packet
    pub fn register_packet<P, S>(mut self, id: u32, recipient: PacketRecipient, serializer: S) -> Self
    where
        P: BedrockPacket + Default + 'static,
        S: BedrockPacketSerializer + Send + Sync + 'static,
    {
        let definition = PacketDefinition {
            id,
            recipient,
            factory: Arc::new(|| Box::new(P::default())),
            serializer: Arc::new(serializer),
        };

        self.packets.insert(TypeId::of::<P>(), definition);
        self
    }

    /// Update the serializer for an existing packet type
    ///
    /// This is the key method for version inheritance - override only
    /// the serializers that changed in the new version.
    pub fn update_serializer<P, S>(mut self, serializer: S) -> Self
    where
        P: BedrockPacket + 'static,
        S: BedrockPacketSerializer + Send + Sync + 'static,
    {
        let type_id = TypeId::of::<P>();

        if let Some(existing) = self.packets.get(&type_id) {
            let updated = PacketDefinition {
                id: existing.id,
                recipient: existing.recipient,
                factory: existing.factory.clone(),
                serializer: Arc::new(serializer),
            };
            self.packets.insert(type_id, updated);
        }

        self
    }

    /// Remove a packet registration
    pub fn deregister_packet<P: BedrockPacket + 'static>(mut self) -> Self {
        self.packets.remove(&TypeId::of::<P>());
        self
    }

    /// Build the codec
    ///
    /// # Panics
    /// Panics if protocol_version is not set, minecraft_version is empty,
    /// or helper_factory is not set.
    pub fn build(self) -> BedrockCodec {
        assert!(
            self.protocol_version >= 0,
            "Protocol version must be set"
        );
        assert!(
            !self.minecraft_version.is_empty(),
            "Minecraft version must be set"
        );
        assert!(
            self.helper_factory.is_some(),
            "Helper factory must be set"
        );

        // Find the largest packet ID to size the vector
        let max_id = self
            .packets
            .values()
            .map(|d| d.id)
            .max()
            .unwrap_or(0) as usize;

        let mut packets_by_id = vec![None; max_id + 1];
        for definition in self.packets.values() {
            packets_by_id[definition.id as usize] = Some(definition.clone());
        }

        BedrockCodec {
            protocol_version: self.protocol_version,
            minecraft_version: self.minecraft_version,
            raknet_protocol_version: self.raknet_protocol_version,
            packets_by_id,
            packets_by_type: self.packets,
            helper_factory: self.helper_factory.unwrap(),
        }
    }
}

impl Default for BedrockCodecBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::TextPacket;

    struct DummySerializer;

    impl BedrockPacketSerializer for DummySerializer {
        fn serialize(
            &self,
            _buf: &mut BytesMut,
            _helper: &mut BedrockCodecHelper,
            _packet: &dyn BedrockPacket,
        ) -> ProtocolResult<()> {
            Ok(())
        }

        fn deserialize(
            &self,
            _buf: &mut Bytes,
            _helper: &mut BedrockCodecHelper,
            _packet: &mut dyn BedrockPacket,
        ) -> ProtocolResult<()> {
            Ok(())
        }
    }

    #[test]
    fn test_codec_builder() {
        let codec = BedrockCodec::builder()
            .protocol_version(291)
            .minecraft_version("1.7.0")
            .helper(|| BedrockCodecHelper::new())
            .register_packet::<TextPacket, _>(9, PacketRecipient::Both, DummySerializer)
            .build();

        assert_eq!(codec.protocol_version(), 291);
        assert_eq!(codec.minecraft_version(), "1.7.0");
        assert_eq!(codec.get_packet_id::<TextPacket>(), Some(9));
    }

    #[test]
    fn test_version_inheritance() {
        let base = BedrockCodec::builder()
            .protocol_version(291)
            .minecraft_version("1.7.0")
            .helper(|| BedrockCodecHelper::new())
            .register_packet::<TextPacket, _>(9, PacketRecipient::Both, DummySerializer)
            .build();

        let derived = BedrockCodec::from_base(&base, 300)
            .minecraft_version("1.8.0")
            .build();

        assert_eq!(derived.protocol_version(), 300);
        assert_eq!(derived.minecraft_version(), "1.8.0");
        // Inherited packet registration
        assert_eq!(derived.get_packet_id::<TextPacket>(), Some(9));
    }
}
