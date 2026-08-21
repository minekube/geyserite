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
//! ## Update 2026-08-20 (Geyser 26.2 diamond merge, `ee8e3d5c0..fac896ef3`)
//!
//! That range's `GameProtocol.java` diff (commit `0dbc38fa6`, "Initial 26.30
//! Support (#6448)", further indicated by `ed861eec2` and `5f3401cf7`) *does*
//! cross the "Geyser actually uses it" threshold from the "Geyser-driven, not
//! dependency-driven" rule (see `upstream/CLAUDE.md`) - same pattern as
//! v944's and v975's crossings: `GameProtocol.java` gains
//! `register(Bedrock_v1001.CODEC, "26.30", "26.31", "26.32", "26.33");` and an
//! `is26_30orHigher()` helper. Checked whether that means real content is now
//! needed here, same as for v944/v975:
//!
//! - `CodecProcessor.java`'s `processCodec()` gains an
//!   `if (codec.getProtocolVersion() < 1001) { ...v712/v748/v776 serializers...
//!   } else { ...v1001 serializers... }` branch for `MobArmorEquipmentPacket`,
//!   `InventoryContentPacket`, `BossEventPacket`. Every codec this crate
//!   currently registers (up to v924; v944/v975/v1001/v2168 are
//!   identity-only and not in `SUPPORTED_PROTOCOLS`, see
//!   `crates/geyserite-core/src/network/protocol.rs`) has
//!   `protocolVersion < 1001`, so this always takes the unchanged `< 1001`
//!   branch - dead code for every protocol we actually negotiate. No wire
//!   behavior change for supported clients.
//! - `is26_30orHigher()` is also consumed by `LivingEntity.java` (attribute
//!   sync gating) and `BedrockInventoryTransactionTranslator.java` (world vs.
//!   container action ordering) - both outside `bedrock-protocol-rs`'s scope
//!   (entity/translator porting, tracked separately) and both unreachable
//!   without a negotiated v1001+ session.
//!
//! Conclusion: same as v975's - everything v1001 introduces here is reachable
//! only once a v1001 codec is actually negotiated. The narrow real slice
//! needed for currently-supported protocols is empty - this module correctly
//! stays identity-only. Re-check this reasoning if `SUPPORTED_PROTOCOLS` ever
//! grows to include 944, 975, or 1001.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v1001/Bedrock_v1001.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v1001/Bedrock_v1001.java

use super::{BedrockCodec, PacketRecipient, VersionedSerializer};
use crate::packet::{
    ClientboundUpdateSoundDataPacket, PartyDestinationCookieResponsePacket,
    SendPartyDestinationCookiePacket,
};

/// Create the v1001 codec by inheriting from v975.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 1001)
        .minecraft_version("1.26.30")
        .raknet_protocol_version(11)
        .register_packet::<ClientboundUpdateSoundDataPacket, _>(
            348,
            PacketRecipient::Client,
            VersionedSerializer::<ClientboundUpdateSoundDataPacket>::new(),
        )
        .register_packet::<SendPartyDestinationCookiePacket, _>(
            349,
            PacketRecipient::Client,
            VersionedSerializer::<SendPartyDestinationCookiePacket>::new(),
        )
        .register_packet::<PartyDestinationCookieResponsePacket, _>(
            350,
            PacketRecipient::Server,
            VersionedSerializer::<PartyDestinationCookieResponsePacket>::new(),
        )
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{v291, v859, v924, v944, v975};
    use crate::packet::{
        AnimatePacket, ClientboundUpdateSoundDataPacket, PartyDestinationCookieResponsePacket,
        SendPartyDestinationCookiePacket, SetTitlePacket, TextPacket,
    };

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
        assert_eq!(
            codec.get_packet_id::<ClientboundUpdateSoundDataPacket>(),
            Some(348)
        );
        assert_eq!(
            codec.get_packet_id::<SendPartyDestinationCookiePacket>(),
            Some(349)
        );
        assert_eq!(
            codec.get_packet_id::<PartyDestinationCookieResponsePacket>(),
            Some(350)
        );
    }
}
