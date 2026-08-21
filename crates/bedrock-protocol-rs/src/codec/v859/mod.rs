//! Protocol version 859 (Minecraft 1.21.120)
//!
//! This version inherits from the base v291. Version-specific serialization
//! differences are handled by the VersionedPacket implementations.
//!
//! ## Changes from previous versions:
//! - AnimatePacket now has a `data` field (handled by VersionedPacket impl)
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v859/Bedrock_v859.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v859/Bedrock_v859.java

use super::{BedrockCodec, PacketRecipient, VersionedSerializer};
use crate::packet::{
    BiomeDefinitionListPacket, ClientCacheBlobStatusPacket, DebugDrawerPacket,
    MovementPredictionSyncPacket, ServerboundDiagnosticsPacket, UpdateClientOptionsPacket,
};

/// Create the v859 codec by inheriting from v291
///
/// Version-specific serialization is handled by VersionedPacket implementations,
/// so we only need to update the protocol version metadata.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 859)
        .minecraft_version("1.21.120")
        .raknet_protocol_version(11)
        .register_packet::<BiomeDefinitionListPacket, _>(
            122,
            PacketRecipient::Client,
            VersionedSerializer::<BiomeDefinitionListPacket>::new(),
        )
        .register_packet::<ClientCacheBlobStatusPacket, _>(
            135,
            PacketRecipient::Server,
            VersionedSerializer::<ClientCacheBlobStatusPacket>::new(),
        )
        .register_packet::<ServerboundDiagnosticsPacket, _>(
            315,
            PacketRecipient::Server,
            VersionedSerializer::<ServerboundDiagnosticsPacket>::new(),
        )
        .register_packet::<MovementPredictionSyncPacket, _>(
            322,
            PacketRecipient::Server,
            VersionedSerializer::<MovementPredictionSyncPacket>::new(),
        )
        .register_packet::<UpdateClientOptionsPacket, _>(
            323,
            PacketRecipient::Server,
            VersionedSerializer::<UpdateClientOptionsPacket>::new(),
        )
        .register_packet::<DebugDrawerPacket, _>(
            328,
            PacketRecipient::Client,
            VersionedSerializer::<DebugDrawerPacket>::new(),
        )
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::v291;
    use crate::packet::{
        AnimatePacket, BiomeDefinitionListPacket, ClientCacheBlobStatusPacket, DebugDrawerPacket,
        MovementPredictionSyncPacket, ServerboundDiagnosticsPacket, SetTitlePacket, TextPacket,
        UpdateClientOptionsPacket,
    };

    #[test]
    fn test_v859_codec() {
        let v291 = v291::create_codec();
        let codec = create_codec(&v291);

        assert_eq!(codec.protocol_version(), 859);
        assert_eq!(codec.minecraft_version(), "1.21.120");

        // All packets inherited from v291
        assert_eq!(codec.get_packet_id::<TextPacket>(), Some(9));
        assert_eq!(codec.get_packet_id::<AnimatePacket>(), Some(44));
        assert_eq!(codec.get_packet_id::<SetTitlePacket>(), Some(88));
        assert_eq!(codec.get_packet_id::<ClientCacheBlobStatusPacket>(), Some(135));
        assert_eq!(codec.get_packet_id::<BiomeDefinitionListPacket>(), Some(122));
        assert_eq!(codec.get_packet_id::<ServerboundDiagnosticsPacket>(), Some(315));
        assert_eq!(codec.get_packet_id::<MovementPredictionSyncPacket>(), Some(322));
        assert_eq!(codec.get_packet_id::<UpdateClientOptionsPacket>(), Some(323));
        assert_eq!(codec.get_packet_id::<DebugDrawerPacket>(), Some(328));
    }

    #[test]
    fn test_version_inheritance() {
        let v291 = v291::create_codec();
        let v859 = create_codec(&v291);

        // Same packet IDs across versions
        assert_eq!(
            v291.get_packet_id::<TextPacket>(),
            v859.get_packet_id::<TextPacket>()
        );
        assert_eq!(
            v291.get_packet_id::<AnimatePacket>(),
            v859.get_packet_id::<AnimatePacket>()
        );

        // Version-specific serialization handled by VersionedPacket impls
    }
}
