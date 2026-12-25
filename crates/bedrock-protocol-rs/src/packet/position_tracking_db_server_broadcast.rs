//! Where the lodestone of a compass is
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PositionTrackingDBServerBroadcastPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PositionTrackingDBServerBroadcastPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum BroadcastAction {
        Update = 0,
        Destroy = 1,
        NotFound = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 153, internal = true)]
pub struct PositionTrackingDBServerBroadcastPacket {
    #[wire(U8)]
    pub action: BroadcastAction,
    pub tracking_id: i32,
    /// A compound in network NBT
    #[wire(NetworkNbt)]
    pub tag: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::{BufMut, BytesMut};

    #[test]
    fn reads_only_its_own_tag() {
        let packet = PositionTrackingDBServerBroadcastPacket {
            action: BroadcastAction::Update,
            tracking_id: 4,
            tag: vec![10, 0, 3, 3, b'd', b'i', b'm', 2, 0],
        };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(&buf[..], [0, 8, 10, 0, 3, 3, b'd', b'i', b'm', 2, 0]);
        buf.put_u8(0xff);
        let mut buf = buf.freeze();
        assert_eq!(PositionTrackingDBServerBroadcastPacket::deserialize(&mut buf, 2169).unwrap(), packet);
        assert_eq!(&buf[..], [0xff]);
    }
}
