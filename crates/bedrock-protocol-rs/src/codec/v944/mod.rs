//! Protocol version 944 (Minecraft 1.26.10)
//!
//! This version inherits from v924. Established as a stepping stone toward the
//! larger v975/v1001/v2168+ jump that Geyser's "Support: Bedrock version 26.0"
//! commit eventually needs - Geyser's own logic does not call into v944-specific
//! behavior yet as of the commit range checked 2026-08-19, so per the
//! "Geyser-driven, not dependency-driven" rule (see `upstream/CLAUDE.md`) this
//! module only establishes version identity, not full packet-body parity.
//!
//! ## Known gaps - NOT yet ported from Bedrock_v944.java
//!
//! - `PlayerAuthInputSerializer_v944` adds a `clientCooldownState` byte to the
//!   optional `ItemUseTransaction` sub-structure (only present when the input
//!   includes an item-use transaction). Real gap for a real 1.26.10+ client's
//!   input stream once v944 is actually negotiated.
//! - `StartGameSerializer_v944` extends `writeServerJoinInformation`/
//!   `readServerJoinInformation` (added in v924, see `v924` module docs) with
//!   2 extra boolean flags when `hasServerJoinInformation` is true (3 total
//!   instead of 1).
//! - `CameraInstructionSerializer_v944`, `CameraSplineSerializer_v944`,
//!   `ClientboundDataDrivenUICloseScreenSerializer_v944`,
//!   `ClientboundDataDrivenUIShowScreenSerializer_v944`,
//!   `VoxelShapesSerializer_v944` - update packets whose base (v924) serializers
//!   are themselves already-documented gaps in the `v924` module; not ported.
//! - `UpdateClientInputLocksSerializer_v944` - not ported (`UpdateClientInputLocksPacket`
//!   does not exist yet in this crate).
//! - Type-map additions (not ported, nothing calls them yet): 3 new container
//!   slot types (RECIPE_FOOD/BLOCKS/FURNACE_ITEMS_CONTAINER, IDs 64-66), 2 new
//!   particle types (PAUSE_MOB_GROWTH, RESET_MOB_GROWTH), 3 new/changed sound
//!   events (PAUSE_GROWTH replaces id 597, RESET_GROWTH at 598, UNDEFINED at 599).
//! - 6 brand-new packet types registered at v944 (IDs 340-345), none of these
//!   Rust types exist yet: `ResourcePacksReadyForValidationPacket` (340),
//!   `LocatorBarPacket` (341), `PartyChangedPacket` (342),
//!   `ServerboundDataDrivenScreenClosedPacket` (343), `SyncWorldClocksPacket` (344),
//!   `ClientboundAttributeLayerSyncPacket` (345).
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v944/Bedrock_v944.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v944/Bedrock_v944.java

use super::BedrockCodec;

/// Create the v944 codec by inheriting from v924.
///
/// `raknetProtocolVersion` is not overridden by `Bedrock_v944.java` (it inherits
/// unchanged from `Bedrock_v924`/`Bedrock_v898`), so this carries forward v924's
/// value of 11.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 944)
        .minecraft_version("1.26.10")
        .raknet_protocol_version(11)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{v291, v859, v924};
    use crate::packet::{AnimatePacket, SetTitlePacket, TextPacket};

    #[test]
    fn test_v944_codec() {
        let v291 = v291::create_codec();
        let v859 = v859::create_codec(&v291);
        let v924 = v924::create_codec(&v859);
        let codec = create_codec(&v924);

        assert_eq!(codec.protocol_version(), 944);
        assert_eq!(codec.minecraft_version(), "1.26.10");
        assert_eq!(codec.raknet_protocol_version(), 11);

        // Packet IDs inherited unchanged from v291/v859/v924
        assert_eq!(codec.get_packet_id::<TextPacket>(), Some(9));
        assert_eq!(codec.get_packet_id::<AnimatePacket>(), Some(44));
        assert_eq!(codec.get_packet_id::<SetTitlePacket>(), Some(88));
    }
}
