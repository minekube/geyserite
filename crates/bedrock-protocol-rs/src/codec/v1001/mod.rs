//! Protocol version 1001 (Minecraft 1.26.30)
//!
//! This version inherits the unchanged packet registrations from v975 and
//! selects v1001 packet bodies through each packet's versioned serializer.
//!
//! ## Known gaps - NOT yet ported from Bedrock_v1001.java
//!
//! `raknetProtocolVersion` is not overridden by `Bedrock_v1001.java` and
//! therefore remains 11. `BossEventPacket` and `StartGamePacket` have their
//! v1001 bodies implemented in their versioned packet serializers.
//!
//! The remaining packets that Cloudburst updates at v1001 still use their
//! inherited wire implementations: `BiomeDefinitionListPacket`,
//! `ClientboundAttributeLayerSyncPacket`,
//! `ClientCacheBlobStatusPacket`, `DebugDrawerPacket`,
//! `GraphicsParameterOverridePacket`, `InventoryContentPacket`,
//! `InventoryTransactionPacket`, `LevelSoundEventPacket` (wired to an updated
//! `SOUND_EVENTS` type map - see below), `MobArmorEquipmentPacket`,
//! `ServerboundDiagnosticsPacket`, `SubChunkRequestPacket`.
//!
//! Three new packet types registered at v1001 are implemented here:
//! `ClientboundUpdateSoundDataPacket` (348), `SendPartyDestinationCookiePacket`
//! (349), `PartyDestinationCookieResponsePacket` (350).
//!
//! `SOUND_EVENTS` type map gains 10 new/replaced entries at IDs 601-611
//! (slime landing, absorb/eject block, geyser eruption start/active/continuous,
//! bucket fill/empty for land animals) - not reflected in this crate's sound
//! event table until a v1001 codec actually negotiates.
//!
//! `BedrockCodecHelper_v1001` behavior required by StartGame is represented in
//! `StartGamePacket`'s versioned serializer.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v1001/Bedrock_v1001.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v1001/Bedrock_v1001.java

use super::{BedrockCodec, PacketRecipient, VersionedSerializer};
use crate::packet::{
    BossEventPacket, ClientboundUpdateSoundDataPacket, PartyDestinationCookieResponsePacket,
    SendPartyDestinationCookiePacket, StartGamePacket,
};

/// Create the v1001 codec by inheriting from v975.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 1001)
        .minecraft_version("1.26.30")
        .raknet_protocol_version(11)
        // These predate v1001 but are not registered by the minimal base
        // codec. Registering them here selects their v1001 packet bodies.
        .register_packet::<StartGamePacket, _>(
            11,
            PacketRecipient::Client,
            VersionedSerializer::<StartGamePacket>::new(),
        )
        .register_packet::<BossEventPacket, _>(
            74,
            PacketRecipient::Client,
            VersionedSerializer::<BossEventPacket>::new(),
        )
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
        BossEventPacket, SendPartyDestinationCookiePacket, SetTitlePacket, StartGamePacket,
        TextPacket,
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
        assert_eq!(codec.get_packet_id::<BossEventPacket>(), Some(74));
        assert_eq!(codec.get_packet_id::<StartGamePacket>(), Some(11));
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
