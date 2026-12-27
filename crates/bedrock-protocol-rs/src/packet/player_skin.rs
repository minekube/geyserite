//! Player skin packet
//!
//! Updates the skin of a player the client already has in its player list.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerSkinPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v390/serializer/PlayerSkinSerializer_v390.java
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v2168/serializer/PlayerSkinSerializer_v2168.java

use uuid::Uuid;

use crate::types::SerializedSkin;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 93, internal = true)]
pub struct PlayerSkinPacket {
    pub uuid: Uuid,
    pub skin: SerializedSkin,
    pub new_skin_name: String,
    pub old_skin_name: String,
    /// On the wire before 2168 only. From then on it is part of the skin.
    #[until(2168)]
    pub trusted_skin: bool,
}

#[cfg(test)]
mod tests {
    use bytes::BytesMut;

    use super::*;
    use crate::packet::VersionedPacket;

    fn bytes(version: i32) -> Vec<u8> {
        let packet = PlayerSkinPacket {
            uuid: Uuid::from_u64_pair(1, 2),
            skin: SerializedSkin {
                arm_size: "slim".into(),
                skin_color: "#0".into(),
                trusted: version >= 2168,
                ..Default::default()
            },
            new_skin_name: "new".into(),
            old_skin_name: "old".into(),
            trusted_skin: version < 2168,
        };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        assert_eq!(PlayerSkinPacket::deserialize(&mut buf.clone().freeze(), version).unwrap(), packet);
        buf.to_vec()
    }

    #[test]
    fn the_trust_moved_into_the_skin() {
        assert!(bytes(2168).ends_with(b"\x04true\x00\x03new\x03old"));
        assert!(bytes(975).ends_with(b"\x03new\x03old\x01"));
    }
}
