//! The versions this crate speaks
//!
//! Protocol 2168 is Cloudburst's `Bedrock_v2168_hotfix4`, which 26.44 uses. 26.40 to 26.43 have the
//! same number and use the plain 2168, which has the same packets as 26.45 (2169).
//!
//! Ported from:
//!   org/cloudburstmc/protocol/bedrock/codec/v924/Bedrock_v924.java
//!   org/cloudburstmc/protocol/bedrock/codec/v944/Bedrock_v944.java
//!   org/cloudburstmc/protocol/bedrock/codec/v975/Bedrock_v975.java
//!   org/cloudburstmc/protocol/bedrock/codec/v1001/Bedrock_v1001.java
//!   org/cloudburstmc/protocol/bedrock/codec/v2168/Bedrock_v2168_hotfix4.java
//!   org/cloudburstmc/protocol/bedrock/codec/v2169/Bedrock_v2169.java
//!   org/cloudburstmc/protocol/bedrock/codec/v2193/Bedrock_v2193.java
//!   org/cloudburstmc/protocol/bedrock/codec/v2225/Bedrock_v2225.java
//!   org/cloudburstmc/protocol/bedrock/codec/v2259/Bedrock_v2259.java

use once_cell::sync::Lazy;

use super::BedrockCodec;

/// All codecs from the oldest version to the newest
pub static CODECS: Lazy<Vec<BedrockCodec>> = Lazy::new(|| {
    [
        (924, "1.26.0"),
        (944, "1.26.10"),
        (975, "1.26.20"),
        (1001, "1.26.30"),
        (2168, "1.26.44"),
        (2169, "1.26.45"),
        (2193, "1.26.50"),
        (2225, "1.26.60"),
        (2259, "1.26.70"),
    ]
    .map(|(protocol, minecraft)| BedrockCodec::new(protocol, minecraft, 11))
    .into()
});

/// The codec of a protocol version
pub fn codec(protocol_version: i32) -> Option<&'static BedrockCodec> {
    CODECS.iter().find(|codec| codec.protocol_version == protocol_version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::*;

    #[test]
    fn a_version_has_only_its_own_packets() {
        let codec = |version| codec(version).unwrap();
        assert_eq!(codec(924).packet_id::<LocatorBarPacket>(), None);
        assert_eq!(codec(944).packet_id::<LocatorBarPacket>(), Some(341));
        assert_eq!(codec(2225).packet_id::<AddVolumeEntityPacket>(), Some(166));
        assert_eq!(codec(2259).packet_id::<AddVolumeEntityPacket>(), None);
        assert!(codec(2259).definition(166).is_none());
    }
}
