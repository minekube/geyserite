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
//!   `GraphicsParameterOverrideSerializer_v924`,
//!   `CameraAimAssistPresetsSerializer_v924`, `ServerboundDataStoreSerializer_v924`,
//!   `ClientboundDataStoreSerializer_v924` - not yet ported at all.
//!   `ServerboundDiagnosticsSerializer_v924` is implemented in
//!   `packet/serverbound_diagnostics.rs` together with its later boundaries.
//! - 7 brand-new packet types introduced at v924 (packet IDs 333-339 in Java):
//!   `ClientboundDataDrivenUIShowScreenPacket`, `ClientboundDataDrivenUICloseAllScreensPacket`,
//!   `ClientboundDataDrivenUIReloadPacket`, `ClientboundTextureShiftPacket`,
//!   `VoxelShapesPacket`, `CameraSplinePacket`, `CameraAimAssistActorPriorityPacket` -
//!   none of these Rust types exist yet.
//!
//! `DebugDrawerSerializer_v924` is implemented in
//! `packet/debug_drawer.rs`, including its v859, v975, and v1001 boundaries.
//!
//! ## Update 2026-08-20 (Geyser 26.2 diamond merge, `ee8e3d5c0..fac896ef3`)
//!
//! That range's `GameProtocol.java` diff (commit `95ef427cb`, "Indicate recent
//! Minecraft version support in Geyser (#6433)") removes the
//! `register(Bedrock_v898.CODEC, "1.21.130", "1.21.131", "1.21.132");` line
//! entirely - Geyser drops `Bedrock_v898` as a connectable protocol. Checked
//! whether that implies a removal here: this crate has never had a
//! `codec::v898` module. The `codec/mod.rs` lazy_static chain goes straight
//! from `CODEC_V859` to `CODEC_V924` (see `create_codec` below, which inherits
//! from `v859`, not `v898`); v898 was never built as its own codec-identity
//! stepping stone in this port. Every `898`-tagged reference elsewhere in the
//! crate (`#[serializer_override(since = 898, ...)]` in `packet/text.rs`,
//! the `version >= 898` branch in `packet/command_request.rs`, etc.) is a
//! wire-format version gate *inside* packet definitions that every codec this
//! crate does register (924 and up, all > 898) inherits unchanged - not a
//! negotiable-protocol identity of its own. So there is nothing to drop:
//! this port's negotiable-protocol floor was already v924, and v898 was never
//! independently reachable through it. No code change made.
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
