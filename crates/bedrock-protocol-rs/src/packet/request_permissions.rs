//! The player wants to change the permissions of another one
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/RequestPermissionsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RequestPermissionsPacket.java

use super::StartGamePlayerPermission;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 185, internal = true)]
pub struct RequestPermissionsPacket {
    pub unique_entity_id: i64,
    #[wire(VarInt)]
    pub permissions: StartGamePlayerPermission,
    /// A bit for each ability
    pub custom_permissions: u16,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::{Bytes, BytesMut};

    #[test]
    fn has_the_bytes_of_cloudburst() {
        let packet = RequestPermissionsPacket {
            unique_entity_id: 3,
            permissions: StartGamePlayerPermission::Operator,
            custom_permissions: 0x102,
        };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(&buf[..], [3, 0, 0, 0, 0, 0, 0, 0, 4, 2, 1]);
        assert_eq!(RequestPermissionsPacket::deserialize(&mut buf.freeze(), 2169).unwrap(), packet);
        assert!(RequestPermissionsPacket::deserialize(&mut Bytes::from_static(&[1, 2]), 2169).is_err());
    }
}
