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

use std::sync::OnceLock;

use super::BedrockCodec;

/// From the oldest version to the newest. A codec is only made once somebody asks for it. The proxy
/// accepts 2168 and later, the older ones stay because Cloudburst has them too and every packet knows
/// its history.
static CODECS: [(i32, &str, OnceLock<BedrockCodec>); 9] = [
    (924, "1.26.0", OnceLock::new()),
    (944, "1.26.10", OnceLock::new()),
    (975, "1.26.20", OnceLock::new()),
    (1001, "1.26.30", OnceLock::new()),
    (2168, "1.26.44", OnceLock::new()),
    (2169, "1.26.45", OnceLock::new()),
    (2193, "1.26.50", OnceLock::new()),
    (2225, "1.26.60", OnceLock::new()),
    (2259, "1.26.70", OnceLock::new()),
];

/// All codecs from the oldest version to the newest
pub fn codecs() -> impl Iterator<Item = &'static BedrockCodec> {
    CODECS.iter().map(|(version, ..)| codec(*version).expect("it is in the list"))
}

/// Whether there is a codec for a protocol version
pub fn has_codec(protocol_version: i32) -> bool {
    CODECS.iter().any(|(version, ..)| *version == protocol_version)
}

/// The codec of a protocol version
pub fn codec(protocol_version: i32) -> Option<&'static BedrockCodec> {
    let (version, minecraft, codec) = CODECS.iter().find(|(version, ..)| *version == protocol_version)?;
    Some(codec.get_or_init(|| BedrockCodec::new(*version, minecraft, 11)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::*;

    #[test]
    fn a_version_has_its_own_codec() {
        let codecs: Vec<_> = codecs().map(|codec| (codec.protocol_version, codec.minecraft_version)).collect();
        assert_eq!((codecs.len(), codecs[0], codecs[8]), (9, (924, "1.26.0"), (2259, "1.26.70")));
        assert!(codecs.is_sorted());
        assert!(std::ptr::eq(codec(2259).unwrap(), codec(2259).unwrap()));
        assert!(codec(2258).is_none());
        assert_eq!([924, 2258, 2259].map(has_codec), [true, false, true]);
    }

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
