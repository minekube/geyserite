//! Client cheat ability packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientCheatAbilityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientCheatAbilityPacket.java
//!
//! Serializers: v567
//!
//! Packet ID: 197 (since v567, deprecated v594)
//!
//! Tier 1 packet: Same format as UpdateAbilitiesPacket.
//!
//! This packet was added in v567 and deprecated in v594. It uses the same
//! serialization format as UpdateAbilitiesPacket (helper.writePlayerAbilities).

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::update_abilities::{AbilityCommandPermission, AbilityLayer, AbilityPlayerPermission};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 197
///
/// Client cheat ability packet.
///
/// ## Deprecation
/// This packet was introduced in v567 and deprecated in v594.
/// Uses the same format as UpdateAbilitiesPacket.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientCheatAbilityPacket.java
#[derive(Debug, Clone, Default)]
pub struct ClientCheatAbilityPacket {
    /// Unique entity ID of the player
    pub unique_entity_id: i64,
    /// Player permission level
    pub player_permission: AbilityPlayerPermission,
    /// Command permission level
    pub command_permission: AbilityCommandPermission,
    /// List of ability layers
    pub ability_layers: Vec<AbilityLayer>,
}

impl ClientCheatAbilityPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 197;

    /// Create a new ClientCheatAbilityPacket
    pub fn new(unique_entity_id: i64) -> Self {
        Self {
            unique_entity_id,
            player_permission: AbilityPlayerPermission::Member,
            command_permission: AbilityCommandPermission::Any,
            ability_layers: Vec::new(),
        }
    }

    /// Set player permission
    pub fn with_player_permission(mut self, permission: AbilityPlayerPermission) -> Self {
        self.player_permission = permission;
        self
    }

    /// Set command permission
    pub fn with_command_permission(mut self, permission: AbilityCommandPermission) -> Self {
        self.command_permission = permission;
        self
    }

    /// Add an ability layer
    pub fn add_layer(mut self, layer: AbilityLayer) -> Self {
        self.ability_layers.push(layer);
        self
    }
}

impl BedrockPacket for ClientCheatAbilityPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // ClientCheatAbility not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ClientCheatAbilityPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.put_i64_le(self.unique_entity_id);
        buf.put_u8(self.player_permission as u8);
        buf.put_u8(self.command_permission as u8);

        // Write ability layers array
        buf.write_unsigned_var_int(self.ability_layers.len() as u32);
        for layer in &self.ability_layers {
            serialize_layer(buf, layer, version);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 10 { // 8 + 1 + 1
            return Err(ProtocolError::BufferUnderflow);
        }

        let unique_entity_id = buf.get_i64_le();
        let player_permission = AbilityPlayerPermission::from_u8(buf.get_u8());
        let command_permission = AbilityCommandPermission::from_u8(buf.get_u8());

        // Read ability layers array
        let count = buf.read_unsigned_var_int()?;
        let mut ability_layers = Vec::with_capacity(count as usize);
        for _ in 0..count {
            ability_layers.push(deserialize_layer(buf, version)?);
        }

        Ok(Self {
            unique_entity_id,
            player_permission,
            command_permission,
            ability_layers,
        })
    }
}

fn serialize_layer(buf: &mut BytesMut, layer: &AbilityLayer, version: i32) {
    buf.put_u16_le(layer.layer_type as u16);
    buf.put_i32_le(layer.abilities_set as i32);
    buf.put_i32_le(layer.ability_values as i32);
    buf.put_f32_le(layer.fly_speed);

    // v776+ adds verticalFlySpeed
    if version >= 776 {
        buf.put_f32_le(layer.vertical_fly_speed);
    }

    buf.put_f32_le(layer.walk_speed);
}

fn deserialize_layer(buf: &mut Bytes, version: i32) -> Result<AbilityLayer, ProtocolError> {
    use crate::packet::update_abilities::AbilityLayerType;

    if buf.remaining() < 18 { // 2 + 4 + 4 + 4 + 4
        return Err(ProtocolError::BufferUnderflow);
    }

    let layer_type = AbilityLayerType::from_u16(buf.get_u16_le());
    let abilities_set = buf.get_i32_le() as u32;
    let ability_values = buf.get_i32_le() as u32;
    let fly_speed = buf.get_f32_le();

    // v776+ adds verticalFlySpeed
    let vertical_fly_speed = if version >= 776 {
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        buf.get_f32_le()
    } else {
        0.05
    };

    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    let walk_speed = buf.get_f32_le();

    Ok(AbilityLayer {
        layer_type,
        abilities_set,
        ability_values,
        fly_speed,
        vertical_fly_speed,
        walk_speed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::update_abilities::{Ability, AbilityLayerType};

    #[test]
    fn test_roundtrip_v567_empty() {
        let packet = ClientCheatAbilityPacket::new(12345);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 567).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ClientCheatAbilityPacket::deserialize(&mut read_buf, 567).unwrap();

        assert_eq!(decoded.unique_entity_id, 12345);
        assert!(decoded.ability_layers.is_empty());
    }

    #[test]
    fn test_roundtrip_v567_with_layers() {
        let mut layer = AbilityLayer::new(AbilityLayerType::Base);
        layer.set_ability(Ability::Build, true, true);
        layer.set_ability(Ability::Mine, true, true);
        layer.fly_speed = 0.05;
        layer.walk_speed = 0.1;

        let packet = ClientCheatAbilityPacket::new(999)
            .with_player_permission(AbilityPlayerPermission::Operator)
            .with_command_permission(AbilityCommandPermission::Admin)
            .add_layer(layer);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 567).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ClientCheatAbilityPacket::deserialize(&mut read_buf, 567).unwrap();

        assert_eq!(decoded.unique_entity_id, 999);
        assert_eq!(decoded.player_permission, AbilityPlayerPermission::Operator);
        assert_eq!(decoded.command_permission, AbilityCommandPermission::Admin);
        assert_eq!(decoded.ability_layers.len(), 1);
        assert!(decoded.ability_layers[0].has_ability(Ability::Build));
        assert!(decoded.ability_layers[0].ability_value(Ability::Build));
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ClientCheatAbilityPacket::packet_id(), 197);
    }
}
