//! Protocol version 975 (Minecraft 1.26.20)
//!
//! This version inherits v944 registrations, adds packet IDs 346 and 347, and
//! selects v975 bodies through each packet's versioned serializer. Geyserite
//! negotiates this codec for Bedrock 26.20 through 26.23.
//!
//! ## Coverage
//!
//! `raknetProtocolVersion` is not overridden by `Bedrock_v975.java` (inherits
//! v944's value of 11 unchanged).
//!
//! The v975 forms used by Geyser's standalone translation paths are ported:
//! command parameter IDs, dimension data, entity events, inventory slot and
//! equipment item descriptors, level sounds, locator bar and party packets,
//! absolute movement, play sound, and enchant options. The two new packet
//! registrations and `BedrockCodecHelper_v975` network item descriptor are
//! also implemented.
//!
//! Remaining codec-wide coverage gaps are the non-null biome chunk-generation
//! payload, attribute-layer sync, debug drawer shapes, the v975 particle event
//! type maps, movement prediction sync, server diagnostics, and client options.
//! Those packet models are not used by the current standalone send/receive
//! paths, but they remain required before the protocol crate can claim generic
//! Cloudburst v975 parity.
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
