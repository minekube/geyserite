//! Protocol version 944 (Minecraft 1.26.10)
//!
//! This version inherits from v924. Originally established as an identity-only
//! stepping stone (no v944-specific behavior was ported, since nothing in
//! Geyser's pinned source called into it). That changed with
//! GeyserMC/Geyser@b728af2e8 ("API 2.9.5 / Bedrock 26.10 support"), which adds
//! `register(Bedrock_v944.CODEC, "26.10");` to `GameProtocol.java` - Geyser now
//! directly consumes this codec, crossing the "Geyser actually uses it" threshold
//! from the "Geyser-driven, not dependency-driven" rule (see `upstream/CLAUDE.md`).
//! This module now ports the genuinely self-contained, narrow wire-format deltas
//! that commit introduces.
//!
//! ## Ported for real
//!
//! - `PlayerAuthInputSerializer_v944`: `clientCooldownState` byte appended to the
//!   optional `ItemUseTransaction` sub-structure. See `ItemUseTransaction::client_cooldown_state`
//!   in `packet/player_auth_input.rs`, gated `if version >= 944`.
//! - `UpdateClientInputLocksSerializer_v944`: drops the `server_position` Vector3f
//!   from the wire entirely (only `lock_component_data` remains). See
//!   `packet/update_client_input_locks.rs`, gated `if version < 944`.
//! - 4 of the 6 new packet types registered at v944 (IDs 340-343), all of which are
//!   either serverbound (must decode correctly to avoid desyncing the packet
//!   stream) or trivially simple: `ResourcePacksReadyForValidationPacket` (340,
//!   empty), `LocatorBarPacket` (341), `PartyChangedPacket` (342),
//!   `ServerboundDataDrivenScreenClosedPacket` (343). See
//!   `packet/v944_new_packets.rs`.
//!
//! ## Still NOT ported - confirmed, not just deferred
//!
//! - `StartGameSerializer_v944`'s `writeServerJoinInfo`/`readServerJoinInfo`
//!   override (3 optional sub-structures - `GatheringsConfigurationJoinInfo`,
//!   `ClientStoreEntrypointConfiguration`, `PresenceConfiguration` - replacing
//!   v924's single hardcoded `false` byte). This is genuinely dead code for
//!   Geyser: `grep -rn "ServerConfigurationJoinInfo" core/src/main/java/` on
//!   GeyserMC/Geyser at b728af2e8 returns zero hits - Geyser never constructs
//!   one, so `StartGamePacket.hasServerJoinInformation` is always written
//!   `false` and the v944 branch never executes, regardless of protocol version.
//!   `packet/start_game.rs` is unchanged and remains correct.
//! - `SyncWorldClocksPacket` (344) remains unported. The complete
//!   `ClientboundAttributeLayerSyncPacket` (345) payload and its v944/v975/v1001
//!   serializer boundaries are implemented in
//!   `packet/clientbound_attribute_layer_sync.rs`.
//! - `CameraInstructionSerializer_v944`, `CameraSplineSerializer_v944`,
//!   `ClientboundDataDrivenUICloseScreenSerializer_v944`,
//!   `ClientboundDataDrivenUIShowScreenSerializer_v944`,
//!   `VoxelShapesSerializer_v944` - update packets whose base (v924) serializers
//!   are themselves already-documented gaps in the `v924` module; not ported.
//! - Type-map additions (nothing calls them yet): 3 new container slot types
//!   (RECIPE_FOOD/BLOCKS/FURNACE_ITEMS_CONTAINER, IDs 64-66), 2 new particle
//!   types (PAUSE_MOB_GROWTH, RESET_MOB_GROWTH), 3 new/changed sound events
//!   (PAUSE_GROWTH replaces id 597, RESET_GROWTH at 598, UNDEFINED at 599).
//!
//! ## Protocol 944 / "26.10" is intentionally NOT yet added to `SUPPORTED_PROTOCOLS`
//!
//! Even with the above ported, `crates/geyserite-core/src/network/protocol.rs`
//! deliberately does not register protocol 944 as connectable yet.
//! GeyserMC/Geyser@b728af2e8 bundles the wire-format changes above with a much
//! larger, unrelated body of work: a custom-block collision-box system rewrite
//! (`GeyserCustomBlockComponents.java`, `BlockShapeRegistryLoader.java`,
//! `CustomBlockRegistryPopulator.java`, ~180-line `MappingsReader_v1.java`
//! rewrite) plus regenerated 1.26.10 resource files (`block_palette.1_26_10.nbt`,
//! `item_components.1_26_10.nbt`, `creative_items.1_26_10.json`,
//! `runtime_item_states.1_26_10.json`, `item_tags.1_26_10.json`). None of that is
//! protocol wire-format work - it's registry/game-logic porting requiring new
//! mapping resources this repo doesn't have yet. Accepting real 1.26.10 clients
//! without it would connect them into a broken custom-block/creative-inventory
//! state. That is the next real batch of work, tracked separately from this
//! codec module.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v944/Bedrock_v944.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v944/Bedrock_v944.java

use super::{BedrockCodec, PacketRecipient, VersionedSerializer};
use crate::packet::{
    ClientboundAttributeLayerSyncPacket, LocatorBarPacket, PartyChangedPacket,
    ResourcePacksReadyForValidationPacket, ServerboundDataDrivenScreenClosedPacket,
};

/// Create the v944 codec by inheriting from v924.
///
/// `raknetProtocolVersion` is not overridden by `Bedrock_v944.java` (it inherits
/// unchanged from `Bedrock_v924`/`Bedrock_v898`), so this carries forward v924's
/// value of 11.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 944)
        .minecraft_version("1.26.10")
        .raknet_protocol_version(11)
        .register_packet::<ResourcePacksReadyForValidationPacket, _>(
            340,
            PacketRecipient::Server,
            VersionedSerializer::<ResourcePacksReadyForValidationPacket>::new(),
        )
        .register_packet::<LocatorBarPacket, _>(
            341,
            PacketRecipient::Client,
            VersionedSerializer::<LocatorBarPacket>::new(),
        )
        .register_packet::<PartyChangedPacket, _>(
            342,
            PacketRecipient::Server,
            VersionedSerializer::<PartyChangedPacket>::new(),
        )
        .register_packet::<ServerboundDataDrivenScreenClosedPacket, _>(
            343,
            PacketRecipient::Server,
            VersionedSerializer::<ServerboundDataDrivenScreenClosedPacket>::new(),
        )
        .register_packet::<ClientboundAttributeLayerSyncPacket, _>(
            345,
            PacketRecipient::Client,
            VersionedSerializer::<ClientboundAttributeLayerSyncPacket>::new(),
        )
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{v291, v859, v924};
    use crate::packet::{
        AnimatePacket, ClientboundAttributeLayerSyncPacket, SetTitlePacket, TextPacket,
    };

    fn build_v944() -> BedrockCodec {
        let v291 = v291::create_codec();
        let v859 = v859::create_codec(&v291);
        let v924 = v924::create_codec(&v859);
        create_codec(&v924)
    }

    #[test]
    fn test_v944_codec() {
        let codec = build_v944();

        assert_eq!(codec.protocol_version(), 944);
        assert_eq!(codec.minecraft_version(), "1.26.10");
        assert_eq!(codec.raknet_protocol_version(), 11);

        // Packet IDs inherited unchanged from v291/v859/v924
        assert_eq!(codec.get_packet_id::<TextPacket>(), Some(9));
        assert_eq!(codec.get_packet_id::<AnimatePacket>(), Some(44));
        assert_eq!(codec.get_packet_id::<SetTitlePacket>(), Some(88));
        assert_eq!(
            codec.get_packet_id::<ClientboundAttributeLayerSyncPacket>(),
            Some(345)
        );

        // Note: UpdateClientInputLocksPacket (196) is not registered in any codec's
        // packet table yet (a pre-existing gap unrelated to the v944 wire-format
        // fix in `packet/update_client_input_locks.rs` - see that module's tests
        // for coverage of the v944 boundary itself).
    }

    #[test]
    fn test_v944_new_packets_registered() {
        let codec = build_v944();

        assert_eq!(
            codec.get_packet_id::<ResourcePacksReadyForValidationPacket>(),
            Some(340)
        );
        assert_eq!(codec.get_packet_id::<LocatorBarPacket>(), Some(341));
        assert_eq!(codec.get_packet_id::<PartyChangedPacket>(), Some(342));
        assert_eq!(
            codec.get_packet_id::<ServerboundDataDrivenScreenClosedPacket>(),
            Some(343)
        );

        // Not registered in v924 - only from v944 onward.
        let v291 = v291::create_codec();
        let v859 = v859::create_codec(&v291);
        let v924 = v924::create_codec(&v859);
        assert_eq!(v924.get_packet_id::<LocatorBarPacket>(), None);
    }
}
