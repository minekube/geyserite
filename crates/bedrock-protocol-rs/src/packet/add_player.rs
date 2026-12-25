//! AddPlayerPacket - spawns a player in the world
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AddPlayerPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AddPlayerPacket.java
//!
//! Serializers: v291, v388, v503, v534, v557. The one of v2225 is not ported, no supported client
//! uses it yet.
//!
//! Packet ID: 12
//!
//! ## Version History
//! - v291: Uses uniqueEntityId and AdventureSettings
//! - v388: Added buildPlatform
//! - v503: Added gameType
//! - v534: Moved uniqueEntityId next to the permissions, replaced AdventureSettings with abilityLayers
//! - v557: Added properties

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;
use uuid::Uuid;

use crate::packet::add_entity::EntityProperties;
use crate::packet::adventure_settings::{AdventureSettingsPacket, CommandPermission, PlayerPermission};
use crate::packet::inventory_content::ItemData;
use crate::packet::set_entity_link::EntityLinkData;
use crate::packet::update_abilities::{
    AbilityCommandPermission, AbilityLayer, AbilityPlayerPermission, UpdateAbilitiesPacket,
};
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{EntityDataMap, ProtocolError, VarIntRead, VarIntWrite};

/// Game type / game mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum GameType {
    #[default]
    Survival = 0,
    Creative = 1,
    Adventure = 2,
    SurvivalViewer = 3,
    CreativeViewer = 4,
    Default = 5,
    Spectator = 6,
}

impl GameType {
    /// Convert from i32
    pub fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Survival),
            1 => Some(Self::Creative),
            2 => Some(Self::Adventure),
            3 => Some(Self::SurvivalViewer),
            4 => Some(Self::CreativeViewer),
            5 => Some(Self::Default),
            6 => Some(Self::Spectator),
            _ => None,
        }
    }
}

/// Packet ID: 12
///
/// Spawns a player in the world. Used when other players join.
#[derive(Debug, Clone, Default)]
pub struct AddPlayerPacket {
    /// Player UUID
    pub uuid: Uuid,
    /// Player username
    pub username: String,
    /// Unique entity ID
    pub unique_entity_id: i64,
    /// Runtime entity ID
    pub runtime_entity_id: u64,
    /// Platform chat ID
    pub platform_chat_id: String,
    /// Player position
    pub position: (f32, f32, f32),
    /// Player velocity/motion
    pub motion: (f32, f32, f32),
    /// Player rotation (pitch, yaw, head_yaw)
    pub rotation: (f32, f32, f32),
    /// Item in hand
    pub hand: ItemData,
    /// Game type/mode (v503+)
    pub game_type: GameType,
    /// Entity metadata (EntityDataMap)
    pub metadata: EntityDataMap,
    /// Entity properties (v557+)
    pub properties: EntityProperties,
    /// What the player may do in the world
    pub player_permission: AbilityPlayerPermission,
    /// Which commands the player may use
    pub command_permission: AbilityCommandPermission,
    /// Ability layers (v534+)
    pub ability_layers: Vec<AbilityLayer>,
    /// Entity links
    pub entity_links: Vec<EntityLinkData>,
    /// Device ID
    pub device_id: String,
    /// Build platform (v388+)
    pub build_platform: i32,
}

impl AddPlayerPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 12;

    /// Create a new AddPlayerPacket
    pub fn new(uuid: Uuid, username: impl Into<String>, runtime_entity_id: u64) -> Self {
        Self {
            uuid,
            username: username.into(),
            unique_entity_id: runtime_entity_id as i64,
            runtime_entity_id,
            platform_chat_id: String::new(),
            position: (0.0, 0.0, 0.0),
            motion: (0.0, 0.0, 0.0),
            rotation: (0.0, 0.0, 0.0),
            hand: ItemData::air(),
            game_type: GameType::Survival,
            metadata: EntityDataMap::default(),
            properties: EntityProperties::default(),
            player_permission: AbilityPlayerPermission::default(),
            command_permission: AbilityCommandPermission::default(),
            ability_layers: Vec::new(),
            entity_links: Vec::new(),
            device_id: String::new(),
            build_platform: crate::packet::BUILD_PLATFORM_UNKNOWN,
        }
    }

    /// Set the position
    pub fn with_position(mut self, x: f32, y: f32, z: f32) -> Self {
        self.position = (x, y, z);
        self
    }

    /// Set the rotation
    pub fn with_rotation(mut self, pitch: f32, yaw: f32, head_yaw: f32) -> Self {
        self.rotation = (pitch, yaw, head_yaw);
        self
    }
}

impl BedrockPacket for AddPlayerPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for AddPlayerPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_uuid(&self.uuid);

        // Username
        buf.write_string(&self.username);

        if version < 534 {
            buf.write_var_long(self.unique_entity_id);
        }

        // Runtime entity ID (unsigned VarLong)
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Platform chat ID
        buf.write_string(&self.platform_chat_id);

        // Position (Vector3f)
        buf.put_f32_le(self.position.0);
        buf.put_f32_le(self.position.1);
        buf.put_f32_le(self.position.2);

        // Motion (Vector3f)
        buf.put_f32_le(self.motion.0);
        buf.put_f32_le(self.motion.1);
        buf.put_f32_le(self.motion.2);

        // Rotation (Vector3f - pitch, yaw, head_yaw)
        buf.put_f32_le(self.rotation.0);
        buf.put_f32_le(self.rotation.1);
        buf.put_f32_le(self.rotation.2);

        // Item in hand
        self.hand.serialize_item(buf, version)?;

        if version >= 503 {
            buf.write_var_int(self.game_type as i32);
        }

        // Metadata (EntityDataMap)
        self.metadata.serialize(buf, version);

        // v557+: Properties come after metadata
        if version >= 557 {
            self.properties.serialize(buf);
        }

        if version < 534 {
            AdventureSettingsPacket {
                command_permission: CommandPermission::from_id(self.command_permission as u32),
                player_permission: PlayerPermission::from_id(self.player_permission as u32),
                unique_entity_id: self.unique_entity_id,
                ..Default::default()
            }
            .serialize(buf, version)?;
        } else {
            // The same fields in the same order as in the packet for later changes
            UpdateAbilitiesPacket {
                unique_entity_id: self.unique_entity_id,
                player_permission: self.player_permission,
                command_permission: self.command_permission,
                ability_layers: self.ability_layers.clone(),
            }
            .serialize(buf, version)?;
        }

        // Entity links
        buf.write_unsigned_var_int(self.entity_links.len() as u32);
        for link in &self.entity_links {
            link.serialize(buf, version);
        }

        // Device ID
        buf.write_string(&self.device_id);

        if version >= 388 {
            buf.put_i32_le(self.build_platform);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let uuid = buf.read_uuid()?;

        // Username
        let username = buf.read_string()?;

        // Unique entity ID (v291-v533 only)
        let mut unique_entity_id = if version < 534 {
            buf.read_var_long()?
        } else {
            0
        };

        // Runtime entity ID
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        // Platform chat ID
        let platform_chat_id = buf.read_string()?;

        // Position (Vector3f)
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let position = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        // Motion (Vector3f)
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let motion = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        // Rotation (Vector3f)
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let rotation = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        // Item in hand
        let hand = ItemData::deserialize_item(buf, version)?;

        // Game type (v503+)
        let game_type = if version >= 503 {
            let game_type_id = buf.read_var_int()?;
            GameType::from_i32(game_type_id).unwrap_or(GameType::Survival)
        } else {
            GameType::Survival
        };

        // Metadata (EntityDataMap)
        let metadata = EntityDataMap::deserialize(buf, version)?;

        // v557+: Properties
        let properties = if version >= 557 {
            EntityProperties::deserialize(buf)?
        } else {
            EntityProperties::default()
        };

        let (player_permission, command_permission, ability_layers) = if version < 534 {
            let settings = AdventureSettingsPacket::deserialize(buf, version)?;
            (
                AbilityPlayerPermission::from_u8(settings.player_permission as u8),
                AbilityCommandPermission::from_u8(settings.command_permission as u8),
                Vec::new(),
            )
        } else {
            let abilities = UpdateAbilitiesPacket::deserialize(buf, version)?;
            unique_entity_id = abilities.unique_entity_id;
            (abilities.player_permission, abilities.command_permission, abilities.ability_layers)
        };

        // Entity links
        let link_count = buf.read_unsigned_var_int()? as usize;
        let mut entity_links = Vec::with_capacity(link_count);
        for _ in 0..link_count {
            entity_links.push(EntityLinkData::deserialize(buf, version)?);
        }

        // Device ID
        let device_id = buf.read_string()?;

        // Build platform (v388+)
        let build_platform = if version >= 388 {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_i32_le()
        } else {
            0
        };

        Ok(Self {
            uuid,
            username,
            unique_entity_id,
            runtime_entity_id,
            platform_chat_id,
            position,
            motion,
            rotation,
            hand,
            game_type,
            metadata,
            properties,
            player_permission,
            command_permission,
            ability_layers,
            entity_links,
            device_id,
            build_platform,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::update_abilities::AbilityLayerType;

    #[test]
    fn test_roundtrip_v291() {
        let packet = AddPlayerPacket {
            uuid: Uuid::new_v4(),
            username: "TestPlayer".to_string(),
            unique_entity_id: 12345,
            runtime_entity_id: 67890,
            platform_chat_id: "".to_string(),
            position: (100.0, 64.0, 200.0),
            motion: (0.0, 0.0, 0.0),
            rotation: (0.0, 90.0, 90.0),
            hand: ItemData::air(),
            game_type: GameType::Survival,
            metadata: EntityDataMap::default(),
            properties: EntityProperties::default(),
            player_permission: AbilityPlayerPermission::Operator,
            command_permission: AbilityCommandPermission::Host,
            ability_layers: vec![],
            entity_links: vec![],
            device_id: "device123".to_string(),
            build_platform: crate::packet::BUILD_PLATFORM_UNKNOWN,
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddPlayerPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.uuid, packet.uuid);
        assert_eq!(decoded.username, "TestPlayer");
        assert_eq!(decoded.unique_entity_id, 12345);
        assert_eq!(decoded.runtime_entity_id, 67890);
        assert_eq!(decoded.position, (100.0, 64.0, 200.0));
        assert_eq!(decoded.device_id, "device123");
    }

    #[test]
    fn test_roundtrip_v534() {
        let mut packet = AddPlayerPacket::new(Uuid::new_v4(), "Player534", 100);
        packet.unique_entity_id = 100;
        packet.position = (10.0, 20.0, 30.0);
        packet.game_type = GameType::Creative;
        packet.build_platform = 2; // Android
        packet.ability_layers.push(AbilityLayer {
            layer_type: AbilityLayerType::Base,
            abilities_set: 0xFFFF,
            ability_values: 0x00FF,
            fly_speed: 0.05,
            walk_speed: 0.1,
            ..Default::default()
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 534).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddPlayerPacket::deserialize(&mut read_buf, 534).unwrap();

        assert_eq!(decoded.username, "Player534");
        assert_eq!(decoded.runtime_entity_id, 100);
        assert_eq!(decoded.unique_entity_id, 100);
        assert_eq!(decoded.game_type, GameType::Creative);
        assert_eq!(decoded.build_platform, 2);
        assert_eq!(decoded.ability_layers.len(), 1);
        assert_eq!(decoded.ability_layers[0].layer_type, AbilityLayerType::Base);
    }

    #[test]
    fn test_roundtrip_v557() {
        use crate::packet::add_entity::{EntityFloatProperty, EntityIntProperty};

        let mut packet = AddPlayerPacket::new(Uuid::nil(), "Player557", 500);
        packet.properties.int_properties.push(EntityIntProperty { index: 0, value: 10 });
        packet.properties.float_properties.push(EntityFloatProperty { index: 1, value: 2.5 });
        packet.game_type = GameType::Adventure;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 557).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddPlayerPacket::deserialize(&mut read_buf, 557).unwrap();

        assert_eq!(decoded.game_type, GameType::Adventure);
        assert_eq!(decoded.properties.int_properties.len(), 1);
        assert_eq!(decoded.properties.int_properties[0].value, 10);
    }

    #[test]
    fn the_end_of_the_packet_has_the_id_the_permissions_and_the_abilities() {
        let mut packet = AddPlayerPacket::new(Uuid::from_u64_pair(1, 2), "", 5);
        packet.unique_entity_id = 5;
        packet.ability_layers.push(AbilityLayer {
            layer_type: AbilityLayerType::Base,
            abilities_set: 3,
            ability_values: 1,
            ..Default::default()
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();

        assert_eq!(buf[..16], [1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
        let mut end = vec![5, 0, 0, 0, 0, 0, 0, 0]; // unique id
        end.extend([1, 0]); // member, any command
        end.extend([1, 1, 0, 3, 0, 0, 0, 1, 0, 0, 0]); // one base layer
        end.extend([0; 12]); // fly speed, vertical fly speed, walk speed
        end.extend([0, 0]); // no links, no device id
        end.extend((-1i32).to_le_bytes()); // unknown platform
        assert!(buf.ends_with(&end), "{:?}", &buf[..]);

        let decoded = AddPlayerPacket::deserialize(&mut buf.freeze(), 2169).unwrap();
        assert_eq!(decoded.uuid, packet.uuid);
        assert_eq!(decoded.ability_layers.len(), 1);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(AddPlayerPacket::PACKET_ID, 12);
        assert_eq!(AddPlayerPacket::packet_id(), 12);
    }
}
