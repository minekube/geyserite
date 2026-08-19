//! Protocol version 2168 (Minecraft 1.26.44, includes the `_hotfix4` revision)
//!
//! This version inherits from v1001 and is the last commit in Protocol's
//! previously-tracked gap (`0ff1fbdf`..`8c215aad`). Geyser's own pinned logic
//! does not reference the `v2168` codec (or anything beyond `codec.v898`) as
//! of the commit range checked 2026-08-19, so per the "Geyser-driven, not
//! dependency-driven" rule (see `upstream/CLAUDE.md`) this module only
//! establishes version identity, not full packet-body parity.
//!
//! Unlike v924/v944/v975/v1001, this Java version has no brand-new packet
//! *types* registered - `Bedrock_v2168.java` only calls `updateSerializer`
//! for existing packets, no `registerPacket` calls. So there are no new
//! packet structs to stub out here, only wire-format changes to existing
//! packets (none applied, for the same Geyser-driven reason as above).
//!
//! This module folds in `Bedrock_v2168_hotfix4.java` (same `protocolVersion`
//! 2168, `minecraftVersion` bumped from "1.26.40" to "1.26.44", one further
//! `SetScorePacket` serializer revision) rather than exposing it as a
//! separate module - CloudburstMC's own hotfixes patch the same protocol
//! version number, they are not a new negotiable version, so there is no
//! reason for a caller here to distinguish "v2168 pre-hotfix4" from
//! "v2168 hotfix4" as separate codec identities.
//!
//! `raknetProtocolVersion` is not overridden by `Bedrock_v2168.java` or its
//! hotfix (inherits v1001's value of 11 unchanged).
//!
//! ## Known gaps - NOT yet ported from Bedrock_v2168.java / Bedrock_v2168_hotfix4.java
//!
//! 25 existing packets get updated serializers at v2168, none ported here -
//! each keeps its v1001 (or earlier) wire format in this crate until
//! something actually negotiates v2168: `AnvilDamagePacket`,
//! `ClientboundMapItemDataPacket`, `ClientboundUpdateSoundDataPacket`,
//! `CraftingDataPacket`, `CreativeContentPacket`, `DimensionDataPacket`,
//! `ItemStackResponsePacket`, `LevelChunkPacket`, `LevelEventPacket`,
//! `LevelEventGenericPacket`, `LevelSoundEventPacket` (rewired to an updated
//! `SOUND_EVENTS` type map - see below), `MoveEntityDeltaPacket`,
//! `MovePlayerPacket`, `PlayerAuthInputPacket`, `PlayerListPacket`,
//! `PlayerLocationPacket`, `PlayerSkinPacket`,
//! `PlayerUpdateEntityOverridesPacket`, `PlaySoundPacket`,
//! `ResourcePackClientResponsePacket`, `ResourcePacksInfoPacket`,
//! `SetScorePacket` (revised twice - once at v2168, again at hotfix4),
//! `SetScoreboardIdentityPacket`, `ServerboundDiagnosticsPacket`,
//! `StartGamePacket`, `StructureBlockUpdatePacket`, `SubChunkPacket`,
//! `TransferPacket`.
//!
//! Type-map deltas not reflected in this crate until a v2168 codec actually
//! negotiates:
//! - `ENTITY_FLAGS` gains bit 130 (`NOT_PICKABLE_FROM_INSIDE`)
//! - `PARTICLE_TYPES` gains IDs 102-104 (orange/red/yellow poplar leaves)
//! - `ENTITY_DATA` changes entity-data index 16 from a single field to a
//!   union of `DISPLAY_BLOCK_STATE`/`DISPLAY_FIREWORK`/`HORSE_FLAGS`/
//!   `WITHER_SKULL_DANGEROUS` (format now depends on which one applies), and
//!   adds index 25 (`UNKNOWN_HORSE_INT_25`)
//! - `LEVEL_EVENTS` wires its particle-type sub-field to the updated
//!   `PARTICLE_TYPES` map above
//! - `ITEM_STACK_REQUEST_TYPES` is rebuilt as its own explicit v2168 type map
//!   (not just extended from v1001's) - IDs 0-17, unchanged mapping vs. prior
//!   versions as far as this diff shows, but Java re-declares it explicitly
//! - `SOUND_EVENTS` replaces ID 611 (was some prior sound, now `MOUNT`) and
//!   inserts 612-614 (`DISMOUNT`, `STRAW_BED_BREAK_LEAVE`, `UNDEFINED`)
//!
//! `BedrockCodecHelper_v2168` is registered but not ported - takes effect
//! only once a v2168 codec is actually built and used.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v2168/Bedrock_v2168.java,
//!              org/cloudburstmc/protocol/bedrock/codec/v2168/Bedrock_v2168_hotfix4.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2168/Bedrock_v2168.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2168/Bedrock_v2168_hotfix4.java

use super::BedrockCodec;

/// Create the v2168 codec (folding in the hotfix4 revision) by inheriting from v1001.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 2168)
        .minecraft_version("1.26.44")
        .raknet_protocol_version(11)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{v291, v859, v924, v944, v975, v1001};
    use crate::packet::{AnimatePacket, SetTitlePacket, TextPacket};

    #[test]
    fn test_v2168_codec() {
        let v291 = v291::create_codec();
        let v859 = v859::create_codec(&v291);
        let v924 = v924::create_codec(&v859);
        let v944 = v944::create_codec(&v924);
        let v975 = v975::create_codec(&v944);
        let v1001 = v1001::create_codec(&v975);
        let codec = create_codec(&v1001);

        assert_eq!(codec.protocol_version(), 2168);
        assert_eq!(codec.minecraft_version(), "1.26.44");
        assert_eq!(codec.raknet_protocol_version(), 11);

        // Packet IDs inherited unchanged from v291/v859/v924/v944/v975/v1001
        assert_eq!(codec.get_packet_id::<TextPacket>(), Some(9));
        assert_eq!(codec.get_packet_id::<AnimatePacket>(), Some(44));
        assert_eq!(codec.get_packet_id::<SetTitlePacket>(), Some(88));
    }
}
