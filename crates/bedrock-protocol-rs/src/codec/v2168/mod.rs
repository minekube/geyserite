//! Protocol version 2168 (Minecraft 1.26.44, includes the `_hotfix4` revision)
//!
//! This version inherits from v1001 and is the last commit in Protocol's
//! previously-tracked gap (`0ff1fbdf`..`8c215aad`). Geyser's current
//! `GameProtocol.java` registers `Bedrock_v2168_hotfix4.CODEC` for all 26.40
//! through 26.44 aliases. The same protocol number therefore uses the hotfix4
//! SetScore serializer in live Geyserite dispatch; see `packet::set_score`.
//!
//! Unlike v924/v944/v975/v1001, this Java version has no brand-new packet
//! *types* registered via `registerPacket` - `Bedrock_v2168.java` only calls
//! `updateSerializer` for existing packets. Two packet *types* were added to
//! this crate as part of this work (`PlayerUpdateEntityOverridesPacket`,
//! `SetScoreboardIdentityPacket`), but both were introduced by Java at earlier
//! versions (v786 and v291 respectively) and only get their serializer
//! *updated* at v2168, matching upstream.
//!
//! All 25 of v2168's `updateSerializer` wire-format changes are now ported
//! directly into each packet's own `VersionedPacket::serialize`/`deserialize`,
//! branching on `version >= 2168`: `AnvilDamagePacket`,
//! `ClientboundMapItemDataPacket`, `ClientboundUpdateSoundDataPacket`,
//! `CraftingDataPacket`, `CreativeContentPacket`, `DimensionDataPacket`,
//! `ItemStackResponsePacket`, `LevelChunkPacket`, `MoveEntityDeltaPacket`,
//! `MovePlayerPacket` (contrary to an earlier, incorrect note here:
//! `MovePlayerSerializer_v2168` is not byte-identical to v419 - it wraps the
//! teleport-cause/entity-type fields in `helper.writeOptional`, which writes an
//! explicit presence bool even for non-teleport moves, unlike v291..v2167's
//! bare `if (mode == TELEPORT)` with no marker at all),
//! `PlayerAuthInputPacket` (verified no change needed beyond v944's existing
//! fields), `PlayerListPacket`, `PlayerLocationPacket`, `PlayerSkinPacket`,
//! `PlayerUpdateEntityOverridesPacket`, `PlaySoundPacket`,
//! `ResourcePackClientResponsePacket`, `ResourcePacksInfoPacket`,
//! `SetScorePacket` (hotfix4 for negotiated protocol 2168; see below),
//! `SetScoreboardIdentityPacket`, `StartGamePacket`,
//! `StructureBlockUpdatePacket`, `SubChunkPacket`, `TransferPacket`.
//! `LevelEventPacket`/`LevelEventGenericPacket`/`LevelSoundEventPacket` only
//! get rewired to updated type maps (see below), not a wire-format change of
//! their own; `ServerboundDiagnosticsPacket` is out of Standalone scope
//! (unrelated to any ported feature here).
//!
//! This module folds in `Bedrock_v2168_hotfix4.java` (same `protocolVersion`
//! 2168, `minecraftVersion` bumped from "1.26.40" to "1.26.44", one further
//! `SetScorePacket` serializer revision) rather than exposing it as a
//! separate module - CloudburstMC's own hotfixes patch the same protocol
//! version number, they are not a new negotiable version. Geyser's own pin
//! registers hotfix4 for the negotiated v2168 aliases, so the live
//! `SetScorePacket` path implements its extra inner presence boolean around
//! an `Invalid` entry's optional objective ID. Cloudburst v2169 deliberately
//! inherits the *plain* v2168 codec, so that packet's version branch returns
//! to the plain layout for protocol 2169; this metadata module itself retains
//! the v2168 hotfix4 identity.
//!
//! `raknetProtocolVersion` is not overridden by `Bedrock_v2168.java` or its
//! hotfix (inherits v1001's value of 11 unchanged).
//!
//! ## Type-map deltas
//!
//! - `ENTITY_FLAGS` gains bit 130 (`NOT_PICKABLE_FROM_INSIDE`) - already
//!   present in `types::entity_data::EntityFlag`.
//! - `PARTICLE_TYPES` gains IDs 102-104 (orange/red/yellow poplar leaves) -
//!   ported as `ParticleType::{Orange,Red,Yellow}PoplarLeaves` plus a new
//!   `PARTICLE_TYPES_V2168` id table in `types::enums`.
//! - `ENTITY_DATA` re-declares entity-data index 16's existing 4-way union
//!   (`DISPLAY_BLOCK_STATE`/`DISPLAY_FIREWORK`/`HORSE_FLAGS`/
//!   `WITHER_SKULL_DANGEROUS` - unchanged in substance since v291, this crate
//!   only had `DISPLAY_FIREWORK` named) and adds index 25
//!   (`UNKNOWN_HORSE_INT_25`); `HORSE_FLAGS`'s wire format also changes from
//!   `Int` to `Long` (`Long2IntTransformer`), which has no effect in this
//!   crate since horse flags are translated into Bedrock's generic entity
//!   flag bitset, not this raw field. See `types::entity_data`'s
//!   `EntityDataTypes` constants for all four plus `UNKNOWN_HORSE_INT_25`.
//! - `LEVEL_EVENTS` wires its particle-type sub-field to the updated
//!   `PARTICLE_TYPES` map above - a consequence of the `ParticleType` change,
//!   no separate action needed.
//! - `ITEM_STACK_REQUEST_TYPES` is rebuilt as its own explicit v2168 type map
//!   (not just extended from v1001's), but IDs 0-17 and names are unchanged -
//!   this crate's `ItemStackRequestActionType` already matches exactly, no
//!   change needed.
//! - `SOUND_EVENTS` replaces ID 611 (was `UNDEFINED` at v1001) with `MOUNT`
//!   and inserts 612-614 (`DISMOUNT`, `STRAW_BED_BREAK_LEAVE`, a new
//!   `UNDEFINED`) - ported as named constants in
//!   `packet::level_sound_event::sound_events` (not currently constructed by
//!   any translator, matching Geyser's own lack of usage at this pin).
//!
//! `BedrockCodecHelper_v2168` and this module's own `create_codec` are not
//! wired to dispatch any of the above: geyserite-core's actual packet
//! dispatch (`session.rs`) calls each packet's own
//! `VersionedPacket::serialize`/`deserialize` directly with a raw
//! `protocol_version: i32`, never through this crate's `BedrockCodec`
//! registry (confirmed - `try_encode`/`try_decode`/`BedrockCodec` have no
//! callers outside this crate's own tests). This module exists for codec
//! identity and packet-ID lookups only; the version branches inside each
//! packet file above are what actually implement v2168 for the live proxy.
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
