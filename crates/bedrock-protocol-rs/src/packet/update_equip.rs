//! Opens the inventory of a mount and says what fits into its slots
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateEquipPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateEquipPacket.java

use super::ContainerType;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 81, internal = true)]
pub struct UpdateEquipPacket {
    pub window_id: u8,
    #[wire(I8)]
    pub window_type: ContainerType,
    pub size: i32,
    #[wire(VarLong)]
    pub unique_entity_id: i64,
    /// A compound in network NBT
    #[wire(NetworkNbt)]
    pub tag: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn has_the_bytes_of_cloudburst() {
        let packet = UpdateEquipPacket {
            window_id: 2,
            window_type: ContainerType::Horse,
            size: 17,
            unique_entity_id: 9,
            tag: vec![10, 0, 9, 5, b's', b'l', b'o', b't', b's', 0, 0, 0],
        };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(&buf[..], [2, 12, 34, 18, 10, 0, 9, 5, b's', b'l', b'o', b't', b's', 0, 0, 0]);
        assert_eq!(UpdateEquipPacket::deserialize(&mut buf.freeze(), 2169).unwrap(), packet);
    }
}
