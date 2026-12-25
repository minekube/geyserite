//! Opens the trades of a villager, or updates them
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateTradePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateTradePacket.java

use super::ContainerType;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 80, internal = true)]
pub struct UpdateTradePacket {
    pub container_id: i8,
    #[wire(I8)]
    pub container_type: ContainerType,
    /// Always 0
    pub size: i32,
    pub trade_tier: i32,
    #[wire(VarLong)]
    pub trader_unique_entity_id: i64,
    #[wire(VarLong)]
    pub player_unique_entity_id: i64,
    pub display_name: String,
    pub new_trading_ui: bool,
    pub using_economy_trade: bool,
    /// A compound in network NBT
    #[wire(NetworkNbt)]
    pub offers: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn has_the_bytes_of_cloudburst() {
        let mut packet = UpdateTradePacket {
            container_id: 3,
            container_type: ContainerType::Trade,
            size: 0,
            trade_tier: 1,
            trader_unique_entity_id: 5,
            player_unique_entity_id: -1,
            display_name: "V".into(),
            new_trading_ui: true,
            using_economy_trade: false,
            offers: vec![10, 0, 1, 1, b'a', 7, 0],
        };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(&buf[..], [3, 15, 0, 2, 10, 1, 1, b'V', 1, 0, 10, 0, 1, 1, b'a', 7, 0]);
        assert_eq!(UpdateTradePacket::deserialize(&mut buf.freeze(), 2169).unwrap(), packet);

        // Without offers it is an empty compound
        packet.offers.clear();
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(&buf[10..], [10, 0, 0]);
    }
}
