//! Boss event packet
//!
//! Manages boss bar display on the client.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BossEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BossEventPacket.java
//!
//! Serializers: v291, v486, v776, v1001
//!
//! Packet ID: 74

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Boss bar action type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum BossEventAction {
    /// Creates the boss bar to the player
    #[default]
    Create = 0,
    /// Registers a player to a boss fight
    RegisterPlayer = 1,
    /// Removes the boss bar from the client
    Remove = 2,
    /// Unregisters a player from a boss fight
    UnregisterPlayer = 3,
    /// Updates the health percentage
    UpdatePercentage = 4,
    /// Updates the title name
    UpdateName = 5,
    /// Updates properties (darkenSky, then falls through to style)
    UpdateProperties = 6,
    /// Updates style (color and overlay)
    UpdateStyle = 7,
    /// Queries boss bar info (v486+)
    Query = 8,
}

impl BossEventAction {
    /// Convert from ordinal value
    pub fn from_ordinal(ordinal: u32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Create),
            1 => Some(Self::RegisterPlayer),
            2 => Some(Self::Remove),
            3 => Some(Self::UnregisterPlayer),
            4 => Some(Self::UpdatePercentage),
            5 => Some(Self::UpdateName),
            6 => Some(Self::UpdateProperties),
            7 => Some(Self::UpdateStyle),
            8 => Some(Self::Query),
            _ => None,
        }
    }
}

/// Packet ID: 74
///
/// Manages boss bar display for the client.
///
/// ## Version History
/// - v291: Initial version
/// - v486: Added Query action
/// - v776: Added filteredTitle for Create/UpdateName
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/BossEventPacket.java
#[derive(Debug, Clone, Default)]
pub struct BossEventPacket {
    /// Unique entity ID of the boss
    pub boss_unique_entity_id: i64,
    /// Action to perform
    pub action: BossEventAction,
    /// Unique entity ID of the player (for RegisterPlayer/UnregisterPlayer/Query)
    pub player_unique_entity_id: i64,
    /// Boss bar title
    pub title: String,
    /// Filtered title (v776+)
    pub filtered_title: String,
    /// Health percentage (0.0 - 1.0)
    pub health_percentage: f32,
    /// Whether to darken the sky (0 or 1)
    pub darken_sky: i16,
    /// Boss bar color
    pub color: u32,
    /// Boss bar overlay pattern
    pub overlay: u32,
}

impl BossEventPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 74;

    /// Create a CREATE action packet
    pub fn create(boss_id: i64, title: &str, health: f32) -> Self {
        Self {
            boss_unique_entity_id: boss_id,
            action: BossEventAction::Create,
            title: title.to_string(),
            health_percentage: health,
            ..Default::default()
        }
    }

    /// Create a REMOVE action packet
    pub fn remove(boss_id: i64) -> Self {
        Self {
            boss_unique_entity_id: boss_id,
            action: BossEventAction::Remove,
            ..Default::default()
        }
    }

    /// Create an UPDATE_PERCENTAGE action packet
    pub fn update_percentage(boss_id: i64, health: f32) -> Self {
        Self {
            boss_unique_entity_id: boss_id,
            action: BossEventAction::UpdatePercentage,
            health_percentage: health,
            ..Default::default()
        }
    }

    /// Create an UPDATE_NAME action packet
    pub fn update_name(boss_id: i64, title: &str) -> Self {
        Self {
            boss_unique_entity_id: boss_id,
            action: BossEventAction::UpdateName,
            title: title.to_string(),
            ..Default::default()
        }
    }

    /// Create a REGISTER_PLAYER action packet
    pub fn register_player(boss_id: i64, player_id: i64) -> Self {
        Self {
            boss_unique_entity_id: boss_id,
            action: BossEventAction::RegisterPlayer,
            player_unique_entity_id: player_id,
            ..Default::default()
        }
    }

    /// Create an UNREGISTER_PLAYER action packet
    pub fn unregister_player(boss_id: i64, player_id: i64) -> Self {
        Self {
            boss_unique_entity_id: boss_id,
            action: BossEventAction::UnregisterPlayer,
            player_unique_entity_id: player_id,
            ..Default::default()
        }
    }
}

impl BedrockPacket for BossEventPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::BossEvent
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for BossEventPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // v1001 replaces the action-dependent body with this fixed layout.
        // The action is a byte rather than a VarInt, and every field is sent.
        if version >= 1001 {
            buf.write_var_long(self.boss_unique_entity_id);
            buf.write_var_long(self.player_unique_entity_id);
            buf.put_u8(self.action as u8);
            buf.write_string(&self.title);
            buf.write_string(&self.filtered_title);
            buf.put_f32_le(self.health_percentage);
            let color = u8::try_from(self.color).map_err(|_| {
                ProtocolError::SerializeError(format!(
                    "v1001 boss event color {} does not fit in an unsigned byte",
                    self.color
                ))
            })?;
            let overlay = u8::try_from(self.overlay).map_err(|_| {
                ProtocolError::SerializeError(format!(
                    "v1001 boss event overlay {} does not fit in an unsigned byte",
                    self.overlay
                ))
            })?;
            buf.put_u8(color);
            buf.put_u8(overlay);
            return Ok(());
        }

        buf.write_var_long(self.boss_unique_entity_id);
        buf.write_unsigned_var_int(self.action as u32);

        match self.action {
            BossEventAction::RegisterPlayer | BossEventAction::UnregisterPlayer => {
                buf.write_var_long(self.player_unique_entity_id);
            }
            BossEventAction::Query if version >= 486 => {
                buf.write_var_long(self.player_unique_entity_id);
            }
            BossEventAction::Create => {
                buf.write_string(&self.title);
                // v776+: filtered title
                if version >= 776 {
                    buf.write_string(&self.filtered_title);
                }
                buf.put_f32_le(self.health_percentage);
                // Fall through to UpdateProperties
                buf.put_i16_le(self.darken_sky);
                // Fall through to UpdateStyle
                buf.write_unsigned_var_int(self.color);
                buf.write_unsigned_var_int(self.overlay);
            }
            BossEventAction::UpdateProperties => {
                buf.put_i16_le(self.darken_sky);
                // Fall through to UpdateStyle
                buf.write_unsigned_var_int(self.color);
                buf.write_unsigned_var_int(self.overlay);
            }
            BossEventAction::UpdateStyle => {
                buf.write_unsigned_var_int(self.color);
                buf.write_unsigned_var_int(self.overlay);
            }
            BossEventAction::UpdatePercentage => {
                buf.put_f32_le(self.health_percentage);
            }
            BossEventAction::UpdateName => {
                buf.write_string(&self.title);
                // v776+: filtered title
                if version >= 776 {
                    buf.write_string(&self.filtered_title);
                }
            }
            BossEventAction::Remove => {
                // No additional data
            }
            _ => {}
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 1001 {
            let boss_unique_entity_id = buf.read_var_long()?;
            let player_unique_entity_id = buf.read_var_long()?;
            let action_ordinal = buf.read_u8()?;
            let action = BossEventAction::from_ordinal(action_ordinal as u32)
                .ok_or(ProtocolError::InvalidEnumValue(action_ordinal as i32))?;
            return Ok(Self {
                boss_unique_entity_id,
                player_unique_entity_id,
                action,
                title: buf.read_string()?,
                filtered_title: buf.read_string()?,
                health_percentage: buf.read_float_le()?,
                color: buf.read_u8()? as u32,
                overlay: buf.read_u8()? as u32,
                // Cloudburst's v1001 serializer removes darkenSky from the wire.
                darken_sky: 0,
            });
        }

        let boss_unique_entity_id = buf.read_var_long()?;
        let action_ordinal = buf.read_unsigned_var_int()?;
        let action = BossEventAction::from_ordinal(action_ordinal)
            .ok_or(ProtocolError::InvalidEnumValue(action_ordinal as i32))?;

        let mut packet = Self {
            boss_unique_entity_id,
            action,
            ..Default::default()
        };

        match action {
            BossEventAction::RegisterPlayer | BossEventAction::UnregisterPlayer => {
                packet.player_unique_entity_id = buf.read_var_long()?;
            }
            BossEventAction::Query if version >= 486 => {
                packet.player_unique_entity_id = buf.read_var_long()?;
            }
            BossEventAction::Create => {
                packet.title = buf.read_string()?;
                if version >= 776 {
                    packet.filtered_title = buf.read_string()?;
                }
                packet.health_percentage = buf.read_float_le()?;
                // Fall through to UpdateProperties
                if buf.remaining() < 2 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                packet.darken_sky = buf.get_i16_le();
                // Fall through to UpdateStyle
                packet.color = buf.read_unsigned_var_int()?;
                packet.overlay = buf.read_unsigned_var_int()?;
            }
            BossEventAction::UpdateProperties => {
                if buf.remaining() < 2 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                packet.darken_sky = buf.get_i16_le();
                // Fall through to UpdateStyle
                packet.color = buf.read_unsigned_var_int()?;
                packet.overlay = buf.read_unsigned_var_int()?;
            }
            BossEventAction::UpdateStyle => {
                packet.color = buf.read_unsigned_var_int()?;
                packet.overlay = buf.read_unsigned_var_int()?;
            }
            BossEventAction::UpdatePercentage => {
                packet.health_percentage = buf.read_float_le()?;
            }
            BossEventAction::UpdateName => {
                packet.title = buf.read_string()?;
                if version >= 776 {
                    packet.filtered_title = buf.read_string()?;
                }
            }
            BossEventAction::Remove => {
                // No additional data
            }
            _ => {}
        }

        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_action_v291() {
        let packet = BossEventPacket::create(12345, "Ender Dragon", 0.75);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BossEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.boss_unique_entity_id, 12345);
        assert_eq!(decoded.action, BossEventAction::Create);
        assert_eq!(decoded.title, "Ender Dragon");
        assert_eq!(decoded.health_percentage, 0.75);
    }

    #[test]
    fn test_create_action_v776() {
        let mut packet = BossEventPacket::create(999, "Wither", 1.0);
        packet.filtered_title = "***".to_string();
        packet.darken_sky = 1;
        packet.color = 2;
        packet.overlay = 1;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 776).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BossEventPacket::deserialize(&mut read_buf, 776).unwrap();

        assert_eq!(decoded.title, "Wither");
        assert_eq!(decoded.filtered_title, "***");
        assert_eq!(decoded.darken_sky, 1);
        assert_eq!(decoded.color, 2);
    }

    #[test]
    fn test_remove_action() {
        let packet = BossEventPacket::remove(555);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BossEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.boss_unique_entity_id, 555);
        assert_eq!(decoded.action, BossEventAction::Remove);
    }

    #[test]
    fn test_register_player() {
        let packet = BossEventPacket::register_player(100, 200);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BossEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.boss_unique_entity_id, 100);
        assert_eq!(decoded.action, BossEventAction::RegisterPlayer);
        assert_eq!(decoded.player_unique_entity_id, 200);
    }

    #[test]
    fn test_update_percentage() {
        let packet = BossEventPacket::update_percentage(777, 0.5);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BossEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.action, BossEventAction::UpdatePercentage);
        assert_eq!(decoded.health_percentage, 0.5);
    }

    #[test]
    fn test_update_name_v776() {
        let mut packet = BossEventPacket::update_name(888, "New Boss Name");
        packet.filtered_title = "Filtered Name".to_string();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 776).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BossEventPacket::deserialize(&mut read_buf, 776).unwrap();

        assert_eq!(decoded.action, BossEventAction::UpdateName);
        assert_eq!(decoded.title, "New Boss Name");
        assert_eq!(decoded.filtered_title, "Filtered Name");
    }

    #[test]
    fn test_query_v486() {
        let packet = BossEventPacket {
            boss_unique_entity_id: 111,
            action: BossEventAction::Query,
            player_unique_entity_id: 222,
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 486).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BossEventPacket::deserialize(&mut read_buf, 486).unwrap();

        assert_eq!(decoded.action, BossEventAction::Query);
        assert_eq!(decoded.player_unique_entity_id, 222);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(BossEventPacket::PACKET_ID, 74);
        assert_eq!(BossEventPacket::packet_id(), 74);
    }

    #[test]
    fn v1001_uses_fixed_wire_layout_for_every_action() {
        let packet = BossEventPacket {
            boss_unique_entity_id: -42,
            player_unique_entity_id: 73,
            action: BossEventAction::UpdateName,
            title: "Boss".to_string(),
            filtered_title: "Filtered Boss".to_string(),
            health_percentage: 0.625,
            darken_sky: 1,
            color: 14,
            overlay: 2,
        };

        let mut actual = BytesMut::new();
        packet.serialize(&mut actual, 1001).unwrap();

        let mut expected = BytesMut::new();
        expected.write_var_long(-42);
        expected.write_var_long(73);
        expected.put_u8(BossEventAction::UpdateName as u8);
        expected.write_string("Boss");
        expected.write_string("Filtered Boss");
        expected.put_f32_le(0.625);
        expected.put_u8(14);
        expected.put_u8(2);
        assert_eq!(actual, expected);

        let mut read_buf = actual.freeze();
        let decoded = BossEventPacket::deserialize(&mut read_buf, 1001).unwrap();
        assert_eq!(decoded.player_unique_entity_id, 73);
        assert_eq!(decoded.action, BossEventAction::UpdateName);
        assert_eq!(decoded.title, "Boss");
        assert_eq!(decoded.filtered_title, "Filtered Boss");
        assert_eq!(decoded.health_percentage, 0.625);
        assert_eq!(decoded.color, 14);
        assert_eq!(decoded.overlay, 2);
        assert_eq!(decoded.darken_sky, 0);
    }

    #[test]
    fn v975_keeps_action_dependent_legacy_layout() {
        let packet = BossEventPacket {
            boss_unique_entity_id: 5,
            player_unique_entity_id: 99,
            action: BossEventAction::UpdateName,
            title: "Legacy".to_string(),
            filtered_title: "Legacy Filtered".to_string(),
            ..Default::default()
        };

        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 975).unwrap();
        let mut expected = BytesMut::new();
        expected.write_var_long(5);
        expected.write_unsigned_var_int(BossEventAction::UpdateName as u32);
        expected.write_string("Legacy");
        expected.write_string("Legacy Filtered");
        assert_eq!(bytes, expected);
    }
}
