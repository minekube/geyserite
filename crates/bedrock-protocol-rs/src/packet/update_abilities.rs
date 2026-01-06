//! Update abilities packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateAbilitiesPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateAbilitiesPacket.java
//!
//! Packet ID: 187
//!
//! Updates player abilities such as flying, building, mining, etc.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Command permission level
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/command/CommandPermission.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum AbilityCommandPermission {
    #[default]
    Any = 0,
    GameDirectors = 1,
    Admin = 2,
    Host = 3,
    Owner = 4,
    Internal = 5,
}

impl AbilityCommandPermission {
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Any,
            1 => Self::GameDirectors,
            2 => Self::Admin,
            3 => Self::Host,
            4 => Self::Owner,
            5 => Self::Internal,
            _ => Self::Any,
        }
    }
}

/// Player permission level
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/PlayerPermission.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum AbilityPlayerPermission {
    Visitor = 0,
    #[default]
    Member = 1,
    Operator = 2,
    Custom = 3,
}

impl AbilityPlayerPermission {
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Visitor,
            1 => Self::Member,
            2 => Self::Operator,
            3 => Self::Custom,
            _ => Self::Visitor,
        }
    }
}

/// Player ability flags
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/Ability.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Ability {
    Build = 0,
    Mine = 1,
    DoorsAndSwitches = 2,
    OpenContainers = 3,
    AttackPlayers = 4,
    AttackMobs = 5,
    OperatorCommands = 6,
    Teleport = 7,
    Invulnerable = 8,
    Flying = 9,
    MayFly = 10,
    Instabuild = 11,
    Lightning = 12,
    FlySpeed = 13,
    WalkSpeed = 14,
    Muted = 15,
    WorldBuilder = 16,
    NoClip = 17,
    /// @since v575
    PrivilegedBuilder = 18,
    /// @since v776
    VerticalFlySpeed = 19,
}

impl Ability {
    /// Get bit mask for this ability
    pub fn bit(&self) -> u32 {
        1 << (*self as u32)
    }

    /// All abilities in order
    pub const ALL: &'static [Ability] = &[
        Ability::Build,
        Ability::Mine,
        Ability::DoorsAndSwitches,
        Ability::OpenContainers,
        Ability::AttackPlayers,
        Ability::AttackMobs,
        Ability::OperatorCommands,
        Ability::Teleport,
        Ability::Invulnerable,
        Ability::Flying,
        Ability::MayFly,
        Ability::Instabuild,
        Ability::Lightning,
        Ability::FlySpeed,
        Ability::WalkSpeed,
        Ability::Muted,
        Ability::WorldBuilder,
        Ability::NoClip,
        Ability::PrivilegedBuilder,
        Ability::VerticalFlySpeed,
    ];
}

/// Ability layer type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/AbilityLayer.Type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u16)]
pub enum AbilityLayerType {
    #[default]
    Cache = 0,
    Base = 1,
    Spectator = 2,
    Commands = 3,
    /// @since v557
    Editor = 4,
    /// @since v712
    LoadingScreen = 5,
}

impl AbilityLayerType {
    pub fn from_u16(value: u16) -> Self {
        match value {
            0 => AbilityLayerType::Cache,
            1 => AbilityLayerType::Base,
            2 => AbilityLayerType::Spectator,
            3 => AbilityLayerType::Commands,
            4 => AbilityLayerType::Editor,
            5 => AbilityLayerType::LoadingScreen,
            _ => AbilityLayerType::Cache,
        }
    }
}

/// Ability layer containing a set of abilities and their values
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/AbilityLayer.java
#[derive(Debug, Clone, Default)]
pub struct AbilityLayer {
    /// The layer type
    pub layer_type: AbilityLayerType,
    /// Abilities that are set (bitfield)
    pub abilities_set: u32,
    /// Ability values (bitfield)
    pub ability_values: u32,
    /// Flying speed
    pub fly_speed: f32,
    /// Vertical fly speed (v776+)
    pub vertical_fly_speed: f32,
    /// Walking speed
    pub walk_speed: f32,
}

impl AbilityLayer {
    /// Create a new AbilityLayer
    pub fn new(layer_type: AbilityLayerType) -> Self {
        Self {
            layer_type,
            abilities_set: 0,
            ability_values: 0,
            fly_speed: 0.05, // Default Minecraft fly speed
            vertical_fly_speed: 0.05,
            walk_speed: 0.1,  // Default Minecraft walk speed
        }
    }

    /// Check if an ability is in the set
    pub fn has_ability(&self, ability: Ability) -> bool {
        (self.abilities_set & ability.bit()) != 0
    }

    /// Check if an ability value is true
    pub fn ability_value(&self, ability: Ability) -> bool {
        (self.ability_values & ability.bit()) != 0
    }

    /// Set an ability in the set
    pub fn set_ability(&mut self, ability: Ability, in_set: bool, value: bool) {
        if in_set {
            self.abilities_set |= ability.bit();
        } else {
            self.abilities_set &= !ability.bit();
        }

        if value {
            self.ability_values |= ability.bit();
        } else {
            self.ability_values &= !ability.bit();
        }
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) {
        buf.put_u16_le(self.layer_type as u16);
        buf.put_i32_le(self.abilities_set as i32);
        buf.put_i32_le(self.ability_values as i32);
        buf.put_f32_le(self.fly_speed);

        // v776+ adds verticalFlySpeed
        if version >= 776 {
            buf.put_f32_le(self.vertical_fly_speed);
        }

        buf.put_f32_le(self.walk_speed);
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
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

        Ok(Self {
            layer_type,
            abilities_set,
            ability_values,
            fly_speed,
            vertical_fly_speed,
            walk_speed,
        })
    }
}

/// Packet ID: 187
///
/// Updates player abilities such as flying, building, mining, etc.
///
/// ## Version History
/// - v534: Introduced (replaced AdventureSettingsPacket)
/// - v776: Added verticalFlySpeed to AbilityLayer
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateAbilitiesPacket.java
#[derive(Debug, Clone, Default)]
pub struct UpdateAbilitiesPacket {
    /// Unique entity ID of the player
    pub unique_entity_id: i64,
    /// Player permission level
    pub player_permission: AbilityPlayerPermission,
    /// Command permission level
    pub command_permission: AbilityCommandPermission,
    /// List of ability layers
    pub ability_layers: Vec<AbilityLayer>,
}

impl UpdateAbilitiesPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 187;

    /// Create a new UpdateAbilitiesPacket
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

impl VersionedPacket for UpdateAbilitiesPacket {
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
            layer.serialize(buf, version);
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
            ability_layers.push(AbilityLayer::deserialize(buf, version)?);
        }

        Ok(Self {
            unique_entity_id,
            player_permission,
            command_permission,
            ability_layers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ability_bits() {
        assert_eq!(Ability::Build.bit(), 1);
        assert_eq!(Ability::Mine.bit(), 2);
        assert_eq!(Ability::Flying.bit(), 1 << 9);
        assert_eq!(Ability::MayFly.bit(), 1 << 10);
    }

    #[test]
    fn test_ability_layer_operations() {
        let mut layer = AbilityLayer::new(AbilityLayerType::Base);

        assert!(!layer.has_ability(Ability::Flying));
        layer.set_ability(Ability::Flying, true, true);
        assert!(layer.has_ability(Ability::Flying));
        assert!(layer.ability_value(Ability::Flying));

        layer.set_ability(Ability::MayFly, true, false);
        assert!(layer.has_ability(Ability::MayFly));
        assert!(!layer.ability_value(Ability::MayFly));
    }

    #[test]
    fn test_roundtrip_v534() {
        let mut layer = AbilityLayer::new(AbilityLayerType::Base);
        layer.set_ability(Ability::Build, true, true);
        layer.set_ability(Ability::Mine, true, true);
        layer.set_ability(Ability::Flying, true, false);
        layer.fly_speed = 0.05;
        layer.walk_speed = 0.1;

        let original = UpdateAbilitiesPacket::new(12345)
            .with_player_permission(AbilityPlayerPermission::Operator)
            .with_command_permission(AbilityCommandPermission::Admin)
            .add_layer(layer);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 534).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateAbilitiesPacket::deserialize(&mut read_buf, 534).unwrap();

        assert_eq!(decoded.unique_entity_id, 12345);
        assert_eq!(decoded.player_permission, AbilityPlayerPermission::Operator);
        assert_eq!(decoded.command_permission, AbilityCommandPermission::Admin);
        assert_eq!(decoded.ability_layers.len(), 1);
        assert!(decoded.ability_layers[0].has_ability(Ability::Build));
        assert!(decoded.ability_layers[0].ability_value(Ability::Build));
        assert!(decoded.ability_layers[0].has_ability(Ability::Flying));
        assert!(!decoded.ability_layers[0].ability_value(Ability::Flying));
    }

    #[test]
    fn test_roundtrip_v776_with_vertical_fly_speed() {
        let mut layer = AbilityLayer::new(AbilityLayerType::Commands);
        layer.fly_speed = 0.1;
        layer.vertical_fly_speed = 0.15;
        layer.walk_speed = 0.2;

        let original = UpdateAbilitiesPacket::new(999)
            .add_layer(layer);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 776).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateAbilitiesPacket::deserialize(&mut read_buf, 776).unwrap();

        assert_eq!(decoded.ability_layers.len(), 1);
        assert!((decoded.ability_layers[0].fly_speed - 0.1).abs() < 0.001);
        assert!((decoded.ability_layers[0].vertical_fly_speed - 0.15).abs() < 0.001);
        assert!((decoded.ability_layers[0].walk_speed - 0.2).abs() < 0.001);
    }

    #[test]
    fn test_multiple_layers() {
        let base_layer = AbilityLayer::new(AbilityLayerType::Base);
        let spectator_layer = AbilityLayer::new(AbilityLayerType::Spectator);

        let original = UpdateAbilitiesPacket::new(1)
            .add_layer(base_layer)
            .add_layer(spectator_layer);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 534).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateAbilitiesPacket::deserialize(&mut read_buf, 534).unwrap();

        assert_eq!(decoded.ability_layers.len(), 2);
        assert_eq!(decoded.ability_layers[0].layer_type, AbilityLayerType::Base);
        assert_eq!(decoded.ability_layers[1].layer_type, AbilityLayerType::Spectator);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(UpdateAbilitiesPacket::packet_id(), 187);
    }
}
