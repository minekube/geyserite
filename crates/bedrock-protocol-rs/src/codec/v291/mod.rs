//! Protocol version 291 (Minecraft 1.7.0) - Base version
//!
//! This is the base version that all other versions inherit from.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v291/Bedrock_v291.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v291/Bedrock_v291.java

use super::{BedrockCodec, BedrockCodecHelper, PacketRecipient, VersionedSerializer};
use crate::packet::{AnimatePacket, LevelEventPacket, MobEffectPacket, PlaySoundPacket, PlayStatusPacket, SetTimePacket, SetTitlePacket, TextPacket};

/// Create the v291 codec
pub fn create_codec() -> BedrockCodec {
    BedrockCodec::builder()
        .protocol_version(291)
        .minecraft_version("1.7.0")
        .raknet_protocol_version(10)
        .helper(BedrockCodecHelper::new)
        // All packets use VersionedSerializer which delegates to VersionedPacket impl
        .register_packet::<PlayStatusPacket, _>(2, PacketRecipient::Client, VersionedSerializer::<PlayStatusPacket>::new())
        .register_packet::<TextPacket, _>(9, PacketRecipient::Both, VersionedSerializer::<TextPacket>::new())
        .register_packet::<SetTimePacket, _>(10, PacketRecipient::Client, VersionedSerializer::<SetTimePacket>::new())
        .register_packet::<LevelEventPacket, _>(25, PacketRecipient::Client, VersionedSerializer::<LevelEventPacket>::new())
        .register_packet::<MobEffectPacket, _>(28, PacketRecipient::Client, VersionedSerializer::<MobEffectPacket>::new())
        .register_packet::<AnimatePacket, _>(44, PacketRecipient::Both, VersionedSerializer::<AnimatePacket>::new())
        .register_packet::<PlaySoundPacket, _>(86, PacketRecipient::Client, VersionedSerializer::<PlaySoundPacket>::new())
        .register_packet::<SetTitlePacket, _>(88, PacketRecipient::Client, VersionedSerializer::<SetTitlePacket>::new())
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BytesMut;

    #[test]
    fn test_v291_codec() {
        let codec = create_codec();
        assert_eq!(codec.protocol_version(), 291);
        assert_eq!(codec.minecraft_version(), "1.7.0");
        assert_eq!(codec.get_packet_id::<TextPacket>(), Some(9));
        assert_eq!(codec.get_packet_id::<AnimatePacket>(), Some(44));
        assert_eq!(codec.get_packet_id::<SetTitlePacket>(), Some(88));
    }

    #[test]
    fn test_codec_encode_decode_text() {
        let codec = create_codec();
        let mut helper = codec.create_helper();

        // Verify helper has correct version
        assert_eq!(helper.protocol_version(), 291);

        // Encode a TextPacket through the codec
        let original = TextPacket::chat("Player1", "Hello!");
        let mut buf = BytesMut::new();
        codec.try_encode(&mut helper, &mut buf, &original).unwrap();

        // Decode it back
        let mut read_buf = buf.freeze();
        let decoded = codec.try_decode(&mut helper, &mut read_buf, 9).unwrap();

        // Verify it's the right type and content
        let decoded_text = decoded.as_any().downcast_ref::<TextPacket>().unwrap();
        assert_eq!(decoded_text.source_name, "Player1");
        assert_eq!(decoded_text.message, "Hello!");
    }

    #[test]
    fn test_codec_encode_decode_animate() {
        let codec = create_codec();
        let mut helper = codec.create_helper();

        let original = AnimatePacket::swing_arm(12345);
        let mut buf = BytesMut::new();
        codec.try_encode(&mut helper, &mut buf, &original).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = codec.try_decode(&mut helper, &mut read_buf, 44).unwrap();

        let decoded_animate = decoded.as_any().downcast_ref::<AnimatePacket>().unwrap();
        assert_eq!(decoded_animate.runtime_entity_id, 12345);
    }

    #[test]
    fn test_codec_encode_decode_set_title() {
        let codec = create_codec();
        let mut helper = codec.create_helper();

        let original = SetTitlePacket::title("Welcome!");
        let mut buf = BytesMut::new();
        codec.try_encode(&mut helper, &mut buf, &original).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = codec.try_decode(&mut helper, &mut read_buf, 88).unwrap();

        let decoded_title = decoded.as_any().downcast_ref::<SetTitlePacket>().unwrap();
        assert_eq!(decoded_title.text, "Welcome!");
    }
}
