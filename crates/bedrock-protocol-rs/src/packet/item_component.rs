//! Item component packet
//!
//! All items of the server, with their ids and the components of the custom ones
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ItemComponentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ItemComponentPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum ItemVersion {
        Legacy = 0,
        DataDriven = 1,
        None = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct ItemDefinition {
    /// Like "minecraft:diamond_sword"
    pub identifier: String,
    pub runtime_id: i16,
    pub component_based: bool,
    #[wire(VarInt)]
    pub version: ItemVersion,
    /// A compound in network NBT
    #[wire(NetworkNbt)]
    pub component_data: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 162, internal = true)]
pub struct ItemComponentPacket {
    #[wire(List<Own, { limits::CLIENTBOUND_LIST }>)]
    pub items: Vec<ItemDefinition>,
}

#[cfg(test)]
mod tests {
    use bytes::BytesMut;

    use super::*;
    use crate::packet::VersionedPacket;

    #[test]
    fn an_item_without_components_has_an_empty_compound() {
        let packet = ItemComponentPacket {
            items: vec![ItemDefinition {
                identifier: "shield".into(),
                runtime_id: 355,
                component_based: true,
                version: ItemVersion::None,
                component_data: vec![],
            }],
        };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(&buf[..], b"\x01\x06shield\x63\x01\x01\x04\x0a\0\0");

        let decoded = ItemComponentPacket::deserialize(&mut buf.freeze(), 2169).unwrap();
        assert_eq!(decoded.items[0].component_data, [10, 0, 0]);
    }
}
