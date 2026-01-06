//! BedrockPacketSerializer trait
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/BedrockPacketSerializer.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/BedrockPacketSerializer.java

use bytes::{Bytes, BytesMut};

use super::BedrockCodecHelper;
use crate::packet::BedrockPacket;
use crate::types::ProtocolResult;

/// Trait for packet serializers
///
/// Serializers are separate from packets, allowing version-specific
/// serialization without modifying packet structs.
///
/// ## Version Inheritance
///
/// New version serializers can extend previous versions:
/// ```ignore
/// pub struct AnimateSerializer_v859;
///
/// impl BedrockPacketSerializer for AnimateSerializer_v859 {
///     fn serialize(&self, buf: &mut BytesMut, helper: &mut BedrockCodecHelper, packet: &dyn BedrockPacket) -> ProtocolResult<()> {
///         let packet = packet.as_any().downcast_ref::<AnimatePacket>().unwrap();
///         // v859-specific serialization with new fields
///     }
/// }
/// ```
///
/// Ported from: org/cloudburstmc/protocol/bedrock/codec/BedrockPacketSerializer.java
pub trait BedrockPacketSerializer {
    /// Serialize a packet to bytes
    fn serialize(
        &self,
        buf: &mut BytesMut,
        helper: &mut BedrockCodecHelper,
        packet: &dyn BedrockPacket,
    ) -> ProtocolResult<()>;

    /// Deserialize a packet from bytes
    fn deserialize(
        &self,
        buf: &mut Bytes,
        helper: &mut BedrockCodecHelper,
        packet: &mut dyn BedrockPacket,
    ) -> ProtocolResult<()>;
}

/// Helper macro for implementing type-safe serializers
///
/// This provides a typed interface while still implementing the trait.
#[macro_export]
macro_rules! impl_packet_serializer {
    ($serializer:ty, $packet:ty, $serialize:expr, $deserialize:expr) => {
        impl $crate::codec::BedrockPacketSerializer for $serializer {
            fn serialize(
                &self,
                buf: &mut ::bytes::BytesMut,
                helper: &mut $crate::codec::BedrockCodecHelper,
                packet: &dyn $crate::packet::BedrockPacket,
            ) -> $crate::types::ProtocolResult<()> {
                let packet = packet
                    .as_any()
                    .downcast_ref::<$packet>()
                    .ok_or_else(|| {
                        $crate::types::ProtocolError::SerializeError(
                            "Wrong packet type".to_string(),
                        )
                    })?;
                let f: fn(&$serializer, &mut ::bytes::BytesMut, &mut $crate::codec::BedrockCodecHelper, &$packet) -> $crate::types::ProtocolResult<()> = $serialize;
                f(self, buf, helper, packet)
            }

            fn deserialize(
                &self,
                buf: &mut ::bytes::Bytes,
                helper: &mut $crate::codec::BedrockCodecHelper,
                packet: &mut dyn $crate::packet::BedrockPacket,
            ) -> $crate::types::ProtocolResult<()> {
                let packet = packet
                    .as_any_mut()
                    .downcast_mut::<$packet>()
                    .ok_or_else(|| {
                        $crate::types::ProtocolError::DeserializeError(
                            "Wrong packet type".to_string(),
                        )
                    })?;
                let f: fn(&$serializer, &mut ::bytes::Bytes, &mut $crate::codec::BedrockCodecHelper, &mut $packet) -> $crate::types::ProtocolResult<()> = $deserialize;
                f(self, buf, helper, packet)
            }
        }
    };
}

use std::marker::PhantomData;
use crate::packet::VersionedPacket;

/// Adapter that wraps a VersionedPacket to implement BedrockPacketSerializer
///
/// This bridges the macro-generated VersionedPacket methods with the
/// runtime codec's BedrockPacketSerializer trait.
///
/// ## Example
/// ```ignore
/// use bedrock_protocol_rs::codec::VersionedSerializer;
/// use bedrock_protocol_rs::packet::TextPacket;
///
/// // Instead of TextSerializer_v291, use:
/// let serializer = VersionedSerializer::<TextPacket>::new();
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct VersionedSerializer<T: VersionedPacket + BedrockPacket + Default> {
    _marker: PhantomData<T>,
}

impl<T: VersionedPacket + BedrockPacket + Default> VersionedSerializer<T> {
    /// Create a new versioned serializer adapter
    pub fn new() -> Self {
        Self { _marker: PhantomData }
    }
}

impl<T: VersionedPacket + BedrockPacket + Default + 'static> BedrockPacketSerializer for VersionedSerializer<T> {
    fn serialize(
        &self,
        buf: &mut BytesMut,
        helper: &mut BedrockCodecHelper,
        packet: &dyn BedrockPacket,
    ) -> ProtocolResult<()> {
        let packet = packet
            .as_any()
            .downcast_ref::<T>()
            .ok_or_else(|| {
                crate::types::ProtocolError::SerializeError(
                    format!("Expected {}", std::any::type_name::<T>()),
                )
            })?;

        // Use the VersionedPacket serialize method with helper's version
        packet.serialize(buf, helper.protocol_version())
    }

    fn deserialize(
        &self,
        buf: &mut Bytes,
        helper: &mut BedrockCodecHelper,
        packet: &mut dyn BedrockPacket,
    ) -> ProtocolResult<()> {
        let packet_mut = packet
            .as_any_mut()
            .downcast_mut::<T>()
            .ok_or_else(|| {
                crate::types::ProtocolError::DeserializeError(
                    format!("Expected {}", std::any::type_name::<T>()),
                )
            })?;

        // Use the VersionedPacket deserialize method with helper's version
        *packet_mut = T::deserialize(buf, helper.protocol_version())?;
        Ok(())
    }
}
