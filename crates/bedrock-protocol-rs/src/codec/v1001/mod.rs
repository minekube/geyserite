//! Protocol version 1001 (Minecraft 1.26.30)
//!
//! This version inherits from v975. Established as a stepping stone toward the
//! larger v2168+ jump that Geyser's "Support: Bedrock version 26.0" commit
//! eventually needs - Geyser's own pinned logic does not reference the `v1001`
//! codec (or anything beyond `codec.v898`) as of the commit range checked
//! 2026-08-19, so per the "Geyser-driven, not dependency-driven" rule (see
//! `upstream/CLAUDE.md`) this module only establishes version identity, not
//! full packet-body parity.
//!
//! ## Known gaps - NOT yet ported from Bedrock_v1001.java
//!
//! `raknetProtocolVersion` is not overridden by `Bedrock_v1001.java` (inherits
//! v975's value of 11 unchanged).
//!
//! 12 existing packets get updated serializers at v1001 (`updateSerializer`
//! calls in `Bedrock_v1001.java`), none ported here - each keeps its v975 (or
//! earlier) wire format in this crate until something actually negotiates
//! v1001: `BiomeDefinitionListPacket`, `BossEventPacket` (defaults a title
//! field per `0ad0c116`), `ClientboundAttributeLayerSyncPacket`,
//! `ClientCacheBlobStatusPacket`, `DebugDrawerPacket`,
//! `GraphicsParameterOverridePacket`, `InventoryContentPacket`,
//! `InventoryTransactionPacket`, `LevelSoundEventPacket` (wired to an updated
//! `SOUND_EVENTS` type map - see below), `MobArmorEquipmentPacket`,
//! `ServerboundDiagnosticsPacket`, `StartGamePacket`, `SubChunkRequestPacket`.
//!
//! 3 brand-new packet types registered at v1001, none exist in this crate yet:
//! `ClientboundUpdateSoundDataPacket` (348), `SendPartyDestinationCookiePacket`
//! (349), `PartyDestinationCookieResponsePacket` (350).
//!
//! `SOUND_EVENTS` type map gains 10 new/replaced entries at IDs 601-611
//! (slime landing, absorb/eject block, geyser eruption start/active/continuous,
//! bucket fill/empty for land animals) - not reflected in this crate's sound
//! event table until a v1001 codec actually negotiates.
//!
//! `BedrockCodecHelper_v1001` is registered but not ported - takes effect only
//! once a v1001 codec is actually built and used.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v1001/Bedrock_v1001.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v1001/Bedrock_v1001.java

use super::BedrockCodec;

/// Create the v1001 codec by inheriting from v975.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 1001)
        .minecraft_version("1.26.30")
        .raknet_protocol_version(11)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{v291, v859, v924, v944, v975};
    use crate::packet::{AnimatePacket, SetTitlePacket, TextPacket};

    #[test]
    fn test_v1001_codec() {
        let v291 = v291::create_codec();
        let v859 = v859::create_codec(&v291);
        let v924 = v924::create_codec(&v859);
        let v944 = v944::create_codec(&v924);
        let v975 = v975::create_codec(&v944);
        let codec = create_codec(&v975);

        assert_eq!(codec.protocol_version(), 1001);
        assert_eq!(codec.minecraft_version(), "1.26.30");
        assert_eq!(codec.raknet_protocol_version(), 11);

        // Packet IDs inherited unchanged from v291/v859/v924/v944/v975
        assert_eq!(codec.get_packet_id::<TextPacket>(), Some(9));
        assert_eq!(codec.get_packet_id::<AnimatePacket>(), Some(44));
        assert_eq!(codec.get_packet_id::<SetTitlePacket>(), Some(88));
    }
}
