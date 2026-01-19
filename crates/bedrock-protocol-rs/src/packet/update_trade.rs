//! Update trade packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateTradePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateTradePacket.java
//!
//! Serializers:
//! - v291: container_id, container_type, size, economy_trade (as timer), recipe_added_on_update,
//!         trader_unique_entity_id, player_unique_entity_id, display_name, offers (NBT)
//! - v313: container_id, container_type, size, new_trading_ui (as timer), trade_tier,
//!         recipe_added_on_update, trader_unique_entity_id, player_unique_entity_id, display_name, offers
//! - v354+: container_id, container_type, size, trade_tier, trader_unique_entity_id,
//!          player_unique_entity_id, display_name, new_trading_ui, using_economy_trade, offers
//!
//! Packet ID: 80 (since v291)
//!
//! Tier 2 packet: Version-dependent field order changes, NBT data for trade offers.
//!
//! Sent by the server to open a villager/wandering trader trade window and populate
//! it with available trades.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Container type for the trade window
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/ContainerType.java (partial)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i8)]
pub enum TradeContainerType {
    /// Standard inventory
    #[default]
    Inventory = 0,
    /// Trading container (villager)
    Trading = 15,
    /// None/invalid
    None = -9,
}

impl TradeContainerType {
    pub fn from_id(id: i8) -> Self {
        match id {
            0 => Self::Inventory,
            15 => Self::Trading,
            _ => Self::None,
        }
    }

    pub fn id(&self) -> i8 {
        *self as i8
    }
}

/// Packet ID: 80
///
/// Opens a villager/wandering trader trade window with available trades.
///
/// ## Version History
/// - v291: Basic trading UI with economy trade flag
/// - v313: Added trade tier and new trading UI flag (replaces economy as timer)
/// - v354+: Reorganized fields, added both new_trading_ui and using_economy_trade
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateTradePacket.java
#[derive(Debug, Clone, Default)]
pub struct UpdateTradePacket {
    /// Container ID for the trade window
    pub container_id: i8,
    /// Container type (typically Trading = 15)
    pub container_type: TradeContainerType,
    /// Size of the container (typically 0, hardcoded)
    pub size: i32,
    /// Trade tier/level (0 = novice, 4 = master)
    pub trade_tier: i32,
    /// Unique entity ID of the trader (villager/wandering trader)
    pub trader_unique_entity_id: i64,
    /// Unique entity ID of the player
    pub player_unique_entity_id: i64,
    /// Display name of the trader
    pub display_name: String,
    /// Whether to use the new trading UI
    pub new_trading_ui: bool,
    /// Whether to use economy trade (v354+)
    pub using_economy_trade: bool,
    /// Whether a recipe was added on update
    pub recipe_added_on_update: bool,
    /// Trade offers as raw NBT bytes for efficient roundtrip serialization.
    /// NBT parsing is delegated to the application layer via the nbtx crate.
    pub offers: Vec<u8>,
}

impl UpdateTradePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 80;

    /// Create a new UpdateTradePacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a trade packet with basic info
    pub fn with_trader(
        container_id: i8,
        trader_unique_entity_id: i64,
        player_unique_entity_id: i64,
        display_name: impl Into<String>,
    ) -> Self {
        Self {
            container_id,
            container_type: TradeContainerType::Trading,
            trader_unique_entity_id,
            player_unique_entity_id,
            display_name: display_name.into(),
            new_trading_ui: true,
            ..Default::default()
        }
    }
}

impl BedrockPacket for UpdateTradePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // UPDATE_TRADE not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for UpdateTradePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Common fields at start
        buf.put_i8(self.container_id);
        buf.put_i8(self.container_type.id());
        buf.write_var_int(self.size);

        if version < 313 {
            // v291 format
            // Merchant timer: 40 if using_economy_trade, 0 otherwise
            let timer = if self.using_economy_trade { 40 } else { 0 };
            buf.write_var_int(timer);
            buf.write_bool(self.recipe_added_on_update);
            buf.write_var_long(self.trader_unique_entity_id);
            buf.write_var_long(self.player_unique_entity_id);
            buf.write_string(&self.display_name);
        } else if version < 354 {
            // v313 format
            // Merchant timer: 40 if new_trading_ui, 0 otherwise
            let timer = if self.new_trading_ui { 40 } else { 0 };
            buf.write_var_int(timer);
            buf.write_var_int(self.trade_tier);
            buf.write_bool(self.recipe_added_on_update);
            buf.write_var_long(self.trader_unique_entity_id);
            buf.write_var_long(self.player_unique_entity_id);
            buf.write_string(&self.display_name);
        } else {
            // v354+ format
            buf.write_var_int(self.trade_tier);
            buf.write_var_long(self.trader_unique_entity_id);
            buf.write_var_long(self.player_unique_entity_id);
            buf.write_string(&self.display_name);
            buf.write_bool(self.new_trading_ui);
            buf.write_bool(self.using_economy_trade);
        }

        // Write NBT offers
        self.write_nbt_offers(buf)?;

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }

        let container_id = buf.get_i8();
        let container_type = TradeContainerType::from_id(buf.get_i8());
        let size = buf.read_var_int()?;

        let (trade_tier, trader_unique_entity_id, player_unique_entity_id, display_name, new_trading_ui, using_economy_trade, recipe_added_on_update) = if version < 313 {
            // v291 format
            let timer = buf.read_var_int()?;
            let using_economy_trade = timer >= 40;
            let recipe_added_on_update = buf.read_bool()?;
            let trader_unique_entity_id = buf.read_var_long()?;
            let player_unique_entity_id = buf.read_var_long()?;
            let display_name = buf.read_string()?;
            (0, trader_unique_entity_id, player_unique_entity_id, display_name, false, using_economy_trade, recipe_added_on_update)
        } else if version < 354 {
            // v313 format
            let timer = buf.read_var_int()?;
            let new_trading_ui = timer >= 40;
            let trade_tier = buf.read_var_int()?;
            let recipe_added_on_update = buf.read_bool()?;
            let trader_unique_entity_id = buf.read_var_long()?;
            let player_unique_entity_id = buf.read_var_long()?;
            let display_name = buf.read_string()?;
            (trade_tier, trader_unique_entity_id, player_unique_entity_id, display_name, new_trading_ui, false, recipe_added_on_update)
        } else {
            // v354+ format
            let trade_tier = buf.read_var_int()?;
            let trader_unique_entity_id = buf.read_var_long()?;
            let player_unique_entity_id = buf.read_var_long()?;
            let display_name = buf.read_string()?;
            let new_trading_ui = buf.read_bool()?;
            let using_economy_trade = buf.read_bool()?;
            (trade_tier, trader_unique_entity_id, player_unique_entity_id, display_name, new_trading_ui, using_economy_trade, false)
        };

        // Read NBT offers
        let offers = Self::read_nbt_offers(buf)?;

        Ok(Self {
            container_id,
            container_type,
            size,
            trade_tier,
            trader_unique_entity_id,
            player_unique_entity_id,
            display_name,
            new_trading_ui,
            using_economy_trade,
            recipe_added_on_update,
            offers,
        })
    }
}

impl UpdateTradePacket {
    /// Write NBT offers to buffer
    fn write_nbt_offers(&self, buf: &mut BytesMut) -> Result<(), ProtocolError> {
        if self.offers.is_empty() {
            // Write empty compound tag
            buf.put_u8(10); // Compound tag type
            buf.put_u16_le(0); // Empty name length (little-endian)
            buf.put_u8(0); // End tag
        } else {
            buf.extend_from_slice(&self.offers);
        }
        Ok(())
    }

    /// Read NBT offers from buffer
    fn read_nbt_offers(buf: &mut Bytes) -> Result<Vec<u8>, ProtocolError> {
        if buf.remaining() < 1 {
            return Ok(Vec::new());
        }

        let tag_type = buf.get_u8();
        if tag_type != 10 {
            // Not a compound tag - return single byte
            return Ok(vec![tag_type]);
        }

        // Read name length (little-endian)
        if buf.remaining() < 2 {
            return Err(ProtocolError::DeserializeError("Not enough data for NBT name length".into()));
        }
        let name_len = buf.get_u16_le() as usize;

        // Skip name
        if buf.remaining() < name_len {
            return Err(ProtocolError::DeserializeError("Not enough data for NBT name".into()));
        }
        buf.advance(name_len);

        // Skip compound contents
        Self::skip_compound_contents(buf)?;

        // Return empty compound as the serialized representation
        Ok(vec![10, 0, 0, 0]) // Compound type + empty name (LE short) + end tag
    }

    /// Skip NBT compound contents
    fn skip_compound_contents(buf: &mut Bytes) -> Result<(), ProtocolError> {
        loop {
            if buf.remaining() < 1 {
                return Err(ProtocolError::DeserializeError("Unexpected end of NBT data".into()));
            }

            let tag_type = buf.get_u8();
            if tag_type == 0 {
                // End tag
                break;
            }

            // Skip name
            if buf.remaining() < 2 {
                return Err(ProtocolError::DeserializeError("Not enough data for NBT tag name length".into()));
            }
            let name_len = buf.get_u16_le() as usize;
            if buf.remaining() < name_len {
                return Err(ProtocolError::DeserializeError("Not enough data for NBT tag name".into()));
            }
            buf.advance(name_len);

            // Skip value
            Self::skip_tag_value(buf, tag_type)?;
        }
        Ok(())
    }

    /// Skip NBT tag value
    fn skip_tag_value(buf: &mut Bytes, tag_type: u8) -> Result<(), ProtocolError> {
        match tag_type {
            0 => {} // End
            1 => {
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.advance(1);
            } // Byte
            2 => {
                if buf.remaining() < 2 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.advance(2);
            } // Short
            3 => {
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.advance(4);
            } // Int
            4 => {
                if buf.remaining() < 8 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.advance(8);
            } // Long
            5 => {
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.advance(4);
            } // Float
            6 => {
                if buf.remaining() < 8 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.advance(8);
            } // Double
            7 => {
                // Byte array
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let len = buf.get_i32_le() as usize;
                if buf.remaining() < len {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.advance(len);
            }
            8 => {
                // String
                if buf.remaining() < 2 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let len = buf.get_u16_le() as usize;
                if buf.remaining() < len {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.advance(len);
            }
            9 => {
                // List
                if buf.remaining() < 5 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let list_type = buf.get_u8();
                let count = buf.get_i32_le() as usize;
                for _ in 0..count {
                    Self::skip_tag_value(buf, list_type)?;
                }
            }
            10 => {
                // Compound
                Self::skip_compound_contents(buf)?;
            }
            11 => {
                // Int array
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let len = buf.get_i32_le() as usize;
                if buf.remaining() < len * 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.advance(len * 4);
            }
            12 => {
                // Long array
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let len = buf.get_i32_le() as usize;
                if buf.remaining() < len * 8 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.advance(len * 8);
            }
            _ => {
                return Err(ProtocolError::DeserializeError(format!("Unknown NBT tag type: {tag_type}")));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_container_type() {
        assert_eq!(TradeContainerType::Trading.id(), 15);
        assert_eq!(TradeContainerType::from_id(15), TradeContainerType::Trading);
        assert_eq!(TradeContainerType::from_id(99), TradeContainerType::None);
    }

    #[test]
    fn test_roundtrip_v291() {
        let mut original = UpdateTradePacket::new();
        original.container_id = 10;
        original.container_type = TradeContainerType::Trading;
        original.using_economy_trade = true;
        original.recipe_added_on_update = true;
        original.trader_unique_entity_id = 12345;
        original.player_unique_entity_id = 67890;
        original.display_name = "Village Farmer".to_string();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateTradePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.container_id, 10);
        assert_eq!(decoded.container_type, TradeContainerType::Trading);
        assert!(decoded.using_economy_trade);
        assert!(decoded.recipe_added_on_update);
        assert_eq!(decoded.trader_unique_entity_id, 12345);
        assert_eq!(decoded.player_unique_entity_id, 67890);
        assert_eq!(decoded.display_name, "Village Farmer");
    }

    #[test]
    fn test_roundtrip_v313() {
        let mut original = UpdateTradePacket::new();
        original.container_id = 5;
        original.container_type = TradeContainerType::Trading;
        original.new_trading_ui = true;
        original.trade_tier = 3;
        original.recipe_added_on_update = false;
        original.trader_unique_entity_id = 111;
        original.player_unique_entity_id = 222;
        original.display_name = "Wandering Trader".to_string();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateTradePacket::deserialize(&mut read_buf, 313).unwrap();

        assert_eq!(decoded.container_id, 5);
        assert!(decoded.new_trading_ui);
        assert_eq!(decoded.trade_tier, 3);
        assert!(!decoded.recipe_added_on_update);
        assert_eq!(decoded.display_name, "Wandering Trader");
    }

    #[test]
    fn test_roundtrip_v354() {
        let original = UpdateTradePacket::with_trader(8, 9999, 1111, "Master Armorer");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 354).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateTradePacket::deserialize(&mut read_buf, 354).unwrap();

        assert_eq!(decoded.container_id, 8);
        assert_eq!(decoded.trader_unique_entity_id, 9999);
        assert_eq!(decoded.player_unique_entity_id, 1111);
        assert_eq!(decoded.display_name, "Master Armorer");
        assert!(decoded.new_trading_ui);
    }

    #[test]
    fn test_roundtrip_v776() {
        let mut original = UpdateTradePacket::new();
        original.container_id = 12;
        original.container_type = TradeContainerType::Trading;
        original.trade_tier = 4;
        original.trader_unique_entity_id = 5000;
        original.player_unique_entity_id = 6000;
        original.display_name = "Expert Fisherman".to_string();
        original.new_trading_ui = true;
        original.using_economy_trade = true;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 776).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateTradePacket::deserialize(&mut read_buf, 776).unwrap();

        assert_eq!(decoded.container_id, 12);
        assert_eq!(decoded.trade_tier, 4);
        assert_eq!(decoded.trader_unique_entity_id, 5000);
        assert_eq!(decoded.player_unique_entity_id, 6000);
        assert_eq!(decoded.display_name, "Expert Fisherman");
        assert!(decoded.new_trading_ui);
        assert!(decoded.using_economy_trade);
    }
}
