//! Protocol version 924 (Minecraft 1.26.0)
//!
//! This version inherits from v859. `geyserite-standalone` already negotiates
//! protocol 924 by default (`DEFAULT_BEDROCK_PROTOCOL` in
//! `geyserite-core::network::protocol`), and several v924 wire-format changes
//! are already ported inline in the affected packet files (version-gated on
//! `version >= 924`), notably `TextPacket` (see `packet::text_v898`, which
//! despite its name already covers the v924 format) and several `StartGamePacket`
//! / `DisconnectPacket` / entity-data-flag fields.
//!
//! ## Known gap - NOT yet ported from Bedrock_v924.java
//!
//! This module only establishes the version identity. The following v924
//! serializer updates and new packets are genuine, real gaps for a real 1.26.0
//! client (Geyser's own logic doesn't call into them yet as of the commit range
//! checked 2026-08-19, so they don't block the current upstream Geyser sync
//! batch, but a real client's wire traffic will still hit these paths):
//!
//! - `BiomeDefinitionListSerializer_v924` - adds an optional `villageType` byte
//!   to the per-biome chunk-gen data structure (small, well-scoped delta from v859).
//! - `BookEditSerializer_v924`, `CameraInstructionSerializer_v924`,
//!   `DebugDrawerSerializer_v924`, `GraphicsParameterOverrideSerializer_v924`,
//!   `CameraAimAssistPresetsSerializer_v924`, `ServerboundDataStoreSerializer_v924`,
//!   `ClientboundDataStoreSerializer_v924`, `ServerboundDiagnosticsSerializer_v924` -
//!   not yet ported at all.
//! - 7 brand-new packet types introduced at v924 (packet IDs 333-339 in Java):
//!   `ClientboundDataDrivenUIShowScreenPacket`, `ClientboundDataDrivenUICloseAllScreensPacket`,
//!   `ClientboundDataDrivenUIReloadPacket`, `ClientboundTextureShiftPacket`,
//!   `VoxelShapesPacket`, `CameraSplinePacket`, `CameraAimAssistActorPriorityPacket` -
//!   none of these Rust types exist yet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v924/Bedrock_v924.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v924/Bedrock_v924.java

use super::BedrockCodec;

/// Create the v924 codec by inheriting from v859.
///
/// `raknetProtocolVersion` is not overridden by `Bedrock_v924.java` (it inherits
/// unchanged from `Bedrock_v898`), so this carries forward v859's value of 11.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 924)
        .minecraft_version("1.26.0")
        .raknet_protocol_version(11)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{v291, v859};
    use crate::packet::{AnimatePacket, SetTitlePacket, TextPacket};

    #[test]
    fn test_v924_codec() {
        let v291 = v291::create_codec();
        let v859 = v859::create_codec(&v291);
        let codec = create_codec(&v859);

        assert_eq!(codec.protocol_version(), 924);
        assert_eq!(codec.minecraft_version(), "1.26.0");

        // Packet IDs inherited unchanged from v291/v859
        assert_eq!(codec.get_packet_id::<TextPacket>(), Some(9));
        assert_eq!(codec.get_packet_id::<AnimatePacket>(), Some(44));
        assert_eq!(codec.get_packet_id::<SetTitlePacket>(), Some(88));
    }
}
