//! Protocol version 975 (Minecraft 1.26.20)
//!
//! This version inherits from v944. Established as a stepping stone toward the
//! larger v1001/v2168+ jump that Geyser's "Support: Bedrock version 26.0"
//! commit eventually needs - Geyser's own pinned logic does not reference the
//! `v975` codec (or anything beyond `codec.v898`) as of the commit range
//! checked 2026-08-19, so per the "Geyser-driven, not dependency-driven" rule
//! (see `upstream/CLAUDE.md`) this module only establishes version identity,
//! not full packet-body parity.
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
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v975/Bedrock_v975.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v975/Bedrock_v975.java

use super::BedrockCodec;

/// Create the v975 codec by inheriting from v944.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 975)
        .minecraft_version("1.26.20")
        .raknet_protocol_version(11)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{v291, v859, v924, v944};
    use crate::packet::{AnimatePacket, SetTitlePacket, TextPacket};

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
    }
}
