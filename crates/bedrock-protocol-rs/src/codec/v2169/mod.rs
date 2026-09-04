//! Protocol version 2169 (Minecraft 1.26.45).
//!
//! Cloudburst's `Bedrock_v2169` is a metadata-only successor to v2168: it
//! clones `Bedrock_v2168.CODEC`, changes the negotiated protocol to 2169 and
//! the advertised game version to 1.26.45, and deliberately keeps the v2168
//! helper plus every registered serializer. There is therefore no new packet
//! wire boundary to duplicate here; inheriting the complete v2168 codec is the
//! exact dependency behaviour, not a compatibility guess.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v2169/Bedrock_v2169.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2169/Bedrock_v2169.java

use super::BedrockCodec;

/// Creates Cloudburst's v2169 codec by retaining v2168's complete wire
/// contract and changing only the negotiated protocol/version metadata.
pub fn create_codec(base: &BedrockCodec) -> BedrockCodec {
    BedrockCodec::from_base(base, 2169)
        .minecraft_version("1.26.45")
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{v1001, v2168, v291, v859, v924, v944, v975};
    use crate::packet::{AnimatePacket, SetTitlePacket, TextPacket};

    #[test]
    fn v2169_is_the_exact_v2168_wire_successor() {
        let v291 = v291::create_codec();
        let v859 = v859::create_codec(&v291);
        let v924 = v924::create_codec(&v859);
        let v944 = v944::create_codec(&v924);
        let v975 = v975::create_codec(&v944);
        let v1001 = v1001::create_codec(&v975);
        let v2168 = v2168::create_codec(&v1001);
        let codec = create_codec(&v2168);

        assert_eq!(codec.protocol_version(), 2169);
        assert_eq!(codec.minecraft_version(), "1.26.45");
        assert_eq!(
            codec.raknet_protocol_version(),
            v2168.raknet_protocol_version()
        );

        // Cloudburst v2169 does not register or replace any serializer. These
        // representative packet IDs must remain inherited from v2168.
        assert_eq!(
            codec.get_packet_id::<TextPacket>(),
            v2168.get_packet_id::<TextPacket>()
        );
        assert_eq!(
            codec.get_packet_id::<AnimatePacket>(),
            v2168.get_packet_id::<AnimatePacket>()
        );
        assert_eq!(
            codec.get_packet_id::<SetTitlePacket>(),
            v2168.get_packet_id::<SetTitlePacket>()
        );
    }
}
