//! Protocol version 975 (Minecraft 1.26.20)
//!
//! This version inherits from v944. Established as a stepping stone toward the
//! larger v1001/v2168+ jump that Geyser's "Support: Bedrock version 26.0"
//! commit eventually needs.
//!
//! ## Update 2026-08-20 (Geyser@607564908, "Feature: 26.20 (#6345)")
//!
//! This commit *does* cross the "Geyser actually uses it" threshold from the
//! "Geyser-driven, not dependency-driven" rule (see `upstream/CLAUDE.md`):
//! `GameProtocol.java` gains `register(Bedrock_v975.CODEC, "26.20");` and a
//! `is1_26_20orHigher()` helper - same pattern as v944's crossing in PR #54.
//! Checked whether that means real content is now needed here (per that PR's
//! precedent), same as it did for v944:
//!
//! - `CodecProcessor.java`'s `processCodec()` gains an
//!   `if (codec.getProtocolVersion() < 975) { ...v748/v291 serializers... }
//!   else { ...v975 serializers... }` branch for `InventorySlotPacket`,
//!   `MoveEntityAbsolutePacket`, `MobEquipmentPacket`. Every codec this crate
//!   currently registers (up to v924; v944/v975 are identity-only and not in
//!   `SUPPORTED_PROTOCOLS`, see `crates/geyserite-core/src/network/protocol.rs`)
//!   has `protocolVersion < 975`, so this always takes the unchanged `< 975`
//!   branch - dead code for every protocol we actually negotiate. No wire
//!   behavior change for supported clients.
//! - `JavaCommandsTranslator.java` briefly gained (then Geyser@7ccf9d3a0
//!   reverted) a `GameProtocol.is1_26_20orHigher(...)` gate that force-disabled
//!   command suggestions on 26.20+ as a temporary crash workaround. Since we
//!   never had `is1_26_20orHigher` (no v975 registration), this add-then-revert
//!   is a no-op for this port either way.
//!
//! Conclusion: unlike v944 (where `PlayerAuthInputSerializer_v944` and
//! `UpdateClientInputLocksSerializer_v944` are version-gated *inside* shared
//! packet codecs and so affect decoding at already-supported protocol
//! versions too), everything v975 introduces here is reachable only once a
//! v975 codec is actually negotiated. The narrow real slice needed for
//! currently-supported protocols is empty - this module correctly stays
//! identity-only. Re-check this reasoning if `SUPPORTED_PROTOCOLS` ever grows
//! to include 944 or 975.
//!
//! ## Known gaps - NOT yet ported from Bedrock_v975.java
//!
//! `raknetProtocolVersion` is not overridden by `Bedrock_v975.java` (inherits
//! v944's value of 11 unchanged).
//!
//! 19 existing packets get updated serializers at v975 (`updateSerializer`
//! calls in `Bedrock_v975.java`), none ported here - each keeps its v944 (or
//! earlier) wire format in this crate until something actually negotiates
//! v975: `AvailableCommandsPacket` (new `CommandParam` type map - 90+ entries,
//! largely a superset/reorder of the existing map), `BiomeDefinitionListPacket`,
//! `ClientboundAttributeLayerSyncPacket`, `DebugDrawerPacket` (new debug-shape
//! rendering data: arrow/box/circle/line/sphere/text variants),
//! `DimensionDataPacket`, `DisconnectPacket`, `EntityEventPacket`,
//! `InventorySlotPacket`, `LevelEventPacket`, `LevelEventGenericPacket`,
//! `LevelSoundEventPacket`, `LocatorBarPacket`, `MobEquipmentPacket`,
//! `MoveEntityAbsolutePacket`, `MovementPredictionSyncPacket`,
//! `PartyChangedPacket`, `PlaySoundPacket`, `PlayerEnchantOptionsPacket`,
//! `ServerboundDiagnosticsPacket`, `UpdateClientOptionsPacket`.
//!
//! 2 brand-new packet types registered at v975, neither exists in this crate
//! yet: `ServerStoreInfoPacket` (346), `ServerPresenceInfoPacket` (347).
//!
//! `BedrockCodecHelper_v975` overrides `readNetworkItemStackDescriptor` (item
//! stack wire format tweak) - not ported, only takes effect once a v975 codec
//! is actually built and used.
//!
//! ## Update 2026-08-20 (Geyser 26.2 diamond merge, `ee8e3d5c0..fac896ef3`)
//!
//! That range's `GameProtocol.java` diff (commit `95ef427cb`, "Indicate recent
//! Minecraft version support in Geyser (#6433)") extends the alias list this
//! codec is registered under from `register(Bedrock_v975.CODEC, "26.20");` to
//! `register(Bedrock_v975.CODEC, "26.20", "26.21", "26.22", "26.23");`.
//! Checked whether this crate has an equivalent alias list to extend: it does
//! not. `BedrockCodec` (`codec/bedrock_codec.rs`) carries a single
//! `minecraft_version: String` field per codec, not a list of accepted
//! version strings - there is no per-codec alias collection anywhere in this
//! crate to update. Geyser's multi-version-string registration is a
//! `GameProtocol.register()`-level (Geyser-side) concept; this port's
//! equivalent is `SUPPORTED_PROTOCOLS` in
//! `geyserite-core/src/network/protocol.rs`, which is out of scope for this
//! crate and, per the task this note originates from, deliberately not
//! touched here. No code change made in `bedrock-protocol-rs`.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v975/Bedrock_v975.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v975/Bedrock_v975.java

use super::{BedrockCodec, PacketRecipient, VersionedSerializer};
use crate::packet::{ServerPresenceInfoPacket, ServerStoreInfoPacket};

/// Create the v975 codec by inheriting from v944.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 975)
        .minecraft_version("1.26.20")
        .raknet_protocol_version(11)
        .register_packet::<ServerStoreInfoPacket, _>(
            346,
            PacketRecipient::Client,
            VersionedSerializer::<ServerStoreInfoPacket>::new(),
        )
        .register_packet::<ServerPresenceInfoPacket, _>(
            347,
            PacketRecipient::Client,
            VersionedSerializer::<ServerPresenceInfoPacket>::new(),
        )
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{v291, v859, v924, v944};
    use crate::packet::{
        AnimatePacket, ServerPresenceInfoPacket, ServerStoreInfoPacket, SetTitlePacket, TextPacket,
    };

    #[test]
    fn test_v975_codec() {
        let v291 = v291::create_codec();
        let v859 = v859::create_codec(&v291);
        let v924 = v924::create_codec(&v859);
        let v944 = v944::create_codec(&v924);
        let codec = create_codec(&v944);

        assert_eq!(codec.protocol_version(), 975);
        assert_eq!(codec.minecraft_version(), "1.26.20");
        assert_eq!(codec.raknet_protocol_version(), 11);

        // Packet IDs inherited unchanged from v291/v859/v924/v944
        assert_eq!(codec.get_packet_id::<TextPacket>(), Some(9));
        assert_eq!(codec.get_packet_id::<AnimatePacket>(), Some(44));
        assert_eq!(codec.get_packet_id::<SetTitlePacket>(), Some(88));
        assert_eq!(codec.get_packet_id::<ServerStoreInfoPacket>(), Some(346));
        assert_eq!(codec.get_packet_id::<ServerPresenceInfoPacket>(), Some(347));
    }
}
