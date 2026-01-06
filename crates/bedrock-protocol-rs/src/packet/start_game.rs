//! Start game packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/StartGamePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/StartGamePacket.java
//!
//! This is the most complex packet in the Bedrock protocol with 80+ fields.
//! Serializers exist for many versions: v313, v407, v465, v503, v527, v534, v544, v567, v589, v776.
//!
//! Packet ID: 11
//!
//! Tier 2 packet: Extremely complex with many version-specific fields.
//! This implementation provides the essential structure - additional fields should be added as needed.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::play_sound::Vector3f;
use crate::packet::game_rules_changed::{GameRuleData, GameRuleValue};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Game type enumeration
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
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
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Survival,
            1 => Self::Creative,
            2 => Self::Adventure,
            3 => Self::SurvivalViewer,
            4 => Self::CreativeViewer,
            5 => Self::Default,
            6 => Self::Spectator,
            _ => Self::Survival,
        }
    }

    pub fn id(&self) -> i32 {
        *self as i32
    }
}

/// Spawn biome type
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i16)]
pub enum SpawnBiomeType {
    #[default]
    Default = 0,
    UserDefined = 1,
}

impl SpawnBiomeType {
    pub fn from_id(id: i16) -> Self {
        match id {
            1 => Self::UserDefined,
            _ => Self::Default,
        }
    }

    pub fn id(&self) -> i16 {
        *self as i16
    }
}

/// Game publish setting
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum GamePublishSetting {
    #[default]
    NoMultiPlay = 0,
    InviteOnly = 1,
    FriendsOnly = 2,
    FriendsOfFriends = 3,
    Public = 4,
}

impl GamePublishSetting {
    pub fn from_id(id: i32) -> Self {
        match id {
            1 => Self::InviteOnly,
            2 => Self::FriendsOnly,
            3 => Self::FriendsOfFriends,
            4 => Self::Public,
            _ => Self::NoMultiPlay,
        }
    }

    pub fn id(&self) -> i32 {
        *self as i32
    }
}

/// Player permission level
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum PlayerPermission {
    Visitor = 0,
    #[default]
    Member = 1,
    Operator = 2,
    Custom = 3,
}

impl PlayerPermission {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Visitor,
            2 => Self::Operator,
            3 => Self::Custom,
            _ => Self::Member,
        }
    }

    pub fn id(&self) -> i32 {
        *self as i32
    }
}

/// Authoritative movement mode
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum AuthoritativeMovementMode {
    #[default]
    Client = 0,
    Server = 1,
    ServerWithRewind = 2,
}

impl AuthoritativeMovementMode {
    pub fn from_id(id: i32) -> Self {
        match id {
            1 => Self::Server,
            2 => Self::ServerWithRewind,
            _ => Self::Client,
        }
    }

    pub fn id(&self) -> i32 {
        *self as i32
    }
}

/// Chat restriction level
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ChatRestrictionLevel {
    #[default]
    None = 0,
    Dropped = 1,
    Disabled = 2,
}

impl ChatRestrictionLevel {
    pub fn from_id(u8: u8) -> Self {
        match u8 {
            1 => Self::Dropped,
            2 => Self::Disabled,
            _ => Self::None,
        }
    }

    pub fn id(&self) -> u8 {
        *self as u8
    }
}

/// Edu shared URI resource
#[derive(Debug, Clone, Default)]
pub struct EduSharedUriResource {
    pub button_name: String,
    pub link_uri: String,
}

impl EduSharedUriResource {
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_string(&self.button_name);
        buf.write_string(&self.link_uri);
    }

    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        Ok(Self {
            button_name: buf.read_string()?,
            link_uri: buf.read_string()?,
        })
    }
}

/// Experiment data
#[derive(Debug, Clone, Default)]
pub struct ExperimentData {
    pub name: String,
    pub enabled: bool,
}

impl ExperimentData {
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_string(&self.name);
        buf.write_bool(self.enabled);
    }

    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        Ok(Self {
            name: buf.read_string()?,
            enabled: buf.read_bool()?,
        })
    }
}

/// Block property data (custom block properties)
#[derive(Debug, Clone, Default)]
pub struct BlockPropertyData {
    pub name: String,
    /// NBT data for block properties (raw bytes for now)
    pub nbt: Vec<u8>,
}

/// Block position
#[derive(Debug, Clone, Default)]
pub struct Vector3i {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl Vector3i {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    pub fn serialize_var(&self, buf: &mut BytesMut) {
        buf.write_var_int(self.x);
        buf.write_unsigned_var_int(self.y as u32);
        buf.write_var_int(self.z);
    }

    pub fn deserialize_var(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        Ok(Self {
            x: buf.read_var_int()?,
            y: buf.read_unsigned_var_int()? as i32,
            z: buf.read_var_int()?,
        })
    }
}

/// Vector2f for rotation
#[derive(Debug, Clone, Default)]
pub struct Vector2f {
    pub x: f32,
    pub y: f32,
}

impl Vector2f {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Packet ID: 11
///
/// Sent after login to initialize the game world.
/// This is the most complex packet in the protocol with 80+ fields.
///
/// ## Important Fields
/// - uniqueEntityId/runtimeEntityId: Player's entity IDs
/// - playerPosition/rotation: Initial spawn location
/// - seed/dimensionId: World generation settings
/// - levelName/levelId: World identification
/// - blockPalette: Block state definitions
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/StartGamePacket.java
#[derive(Debug, Clone, Default)]
pub struct StartGamePacket {
    // Entity IDs
    pub unique_entity_id: i64,
    pub runtime_entity_id: u64,
    pub player_game_type: GameType,
    pub player_position: Vector3f,
    pub rotation: Vector2f,

    // Level settings
    pub seed: i64,
    pub spawn_biome_type: SpawnBiomeType,
    pub custom_biome_name: String,
    pub dimension_id: i32,
    pub generator_id: i32,
    pub level_game_type: GameType,
    pub difficulty: i32,
    pub default_spawn: Vector3i,
    pub achievements_disabled: bool,
    pub day_cycle_stop_time: i32,
    pub edu_edition_offers: i32,
    pub edu_features_enabled: bool,
    pub education_production_id: String,
    pub rain_level: f32,
    pub lightning_level: f32,
    pub platform_locked_content_confirmed: bool,
    pub multiplayer_game: bool,
    pub broadcasting_to_lan: bool,
    pub xbl_broadcast_mode: GamePublishSetting,
    pub platform_broadcast_mode: GamePublishSetting,
    pub commands_enabled: bool,
    pub texture_packs_required: bool,
    pub experiments: Vec<ExperimentData>,
    pub experiments_previously_toggled: bool,
    pub bonus_chest_enabled: bool,
    pub starting_with_map: bool,
    pub trusting_players: bool,
    pub default_player_permission: PlayerPermission,
    pub server_chunk_tick_range: i32,
    pub behavior_pack_locked: bool,
    pub resource_pack_locked: bool,
    pub from_locked_world_template: bool,
    pub using_msa_gamertags_only: bool,
    pub from_world_template: bool,
    pub world_template_option_locked: bool,
    pub only_spawning_v1_villagers: bool,
    pub vanilla_version: String,
    pub limited_world_width: i32,
    pub limited_world_height: i32,
    pub nether_type: bool,
    pub edu_shared_uri_resource: EduSharedUriResource, // v465+
    pub force_experimental_gameplay: Option<bool>,
    pub chat_restriction_level: ChatRestrictionLevel, // v545+
    pub disabling_player_interactions: bool, // v545+
    pub disabling_personas: bool, // v545+
    pub disabling_custom_skins: bool, // v545+

    // Level info
    pub level_id: String,
    pub level_name: String,
    pub premium_world_template_id: String,
    pub trial: bool,

    // Movement settings
    pub authoritative_movement_mode: AuthoritativeMovementMode,
    pub rewind_history_size: i32,
    pub server_authoritative_block_breaking: bool,

    // Other
    pub current_tick: i64,
    pub enchantment_seed: i32,
    /// Block palette NBT data (raw bytes)
    pub block_palette_nbt: Vec<u8>,
    pub block_properties: Vec<BlockPropertyData>,
    /// Item definitions (deprecated in v776)
    pub item_definitions_count: u32,
    pub multiplayer_correlation_id: String,
    pub inventories_server_authoritative: bool, // v407+
    pub server_engine: String, // v440+
    /// Player property NBT data (raw bytes, v527+)
    pub player_property_data: Vec<u8>,
    pub block_registry_checksum: i64, // v475+
    pub world_template_id: [u8; 16], // v527+ (UUID as bytes)
    pub client_side_generation_enabled: bool, // v545+
    pub emote_chat_muted: bool, // v567+
    pub block_network_ids_hashed: bool, // v582+
    pub created_in_editor: bool, // v582+
    pub exported_from_editor: bool, // v582+

    // Game rules
    pub game_rules: Vec<GameRuleData>,

    // v685+ additions
    pub server_id: String,
    pub world_id: String,
    pub scenario_id: String,
}

impl StartGamePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 11;

    /// Create a new StartGamePacket with minimal required data
    pub fn new(
        unique_entity_id: i64,
        runtime_entity_id: u64,
        position: Vector3f,
        level_name: &str,
    ) -> Self {
        Self {
            unique_entity_id,
            runtime_entity_id,
            player_position: position,
            level_name: level_name.to_string(),
            vanilla_version: "1.21.0".to_string(),
            ..Default::default()
        }
    }
}

impl BedrockPacket for StartGamePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::StartGame
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for StartGamePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Entity IDs
        buf.write_var_long(self.unique_entity_id);
        buf.write_unsigned_var_long(self.runtime_entity_id);
        buf.write_var_int(self.player_game_type.id());

        // Player position
        buf.write_float_le(self.player_position.x);
        buf.write_float_le(self.player_position.y);
        buf.write_float_le(self.player_position.z);

        // Rotation
        buf.write_float_le(self.rotation.x);
        buf.write_float_le(self.rotation.y);

        // Level settings
        buf.put_i64_le(self.seed);
        buf.put_i16_le(self.spawn_biome_type.id());
        buf.write_string(&self.custom_biome_name);
        buf.write_var_int(self.dimension_id);
        buf.write_var_int(self.generator_id);
        buf.write_var_int(self.level_game_type.id());

        if version >= 776 {
            buf.write_bool(false); // isHardcore placeholder
        }

        buf.write_var_int(self.difficulty);
        self.default_spawn.serialize_var(buf);
        buf.write_bool(self.achievements_disabled);

        if version >= 534 {
            buf.write_var_int(0); // editorWorldType placeholder
        }

        if version >= 582 {
            buf.write_bool(self.created_in_editor);
            buf.write_bool(self.exported_from_editor);
        }

        buf.write_var_int(self.day_cycle_stop_time);
        buf.write_var_int(self.edu_edition_offers);
        buf.write_bool(self.edu_features_enabled);
        buf.write_string(&self.education_production_id);
        buf.write_float_le(self.rain_level);
        buf.write_float_le(self.lightning_level);
        buf.write_bool(self.platform_locked_content_confirmed);
        buf.write_bool(self.multiplayer_game);
        buf.write_bool(self.broadcasting_to_lan);
        buf.write_var_int(self.xbl_broadcast_mode.id());
        buf.write_var_int(self.platform_broadcast_mode.id());
        buf.write_bool(self.commands_enabled);
        buf.write_bool(self.texture_packs_required);

        // Game rules
        buf.write_unsigned_var_int(self.game_rules.len() as u32);
        for rule in &self.game_rules {
            buf.write_string(&rule.name);
            buf.write_bool(rule.editable);
            buf.write_unsigned_var_int(rule.value.type_id());
            match &rule.value {
                GameRuleValue::Bool(v) => buf.write_bool(*v),
                GameRuleValue::Int(v) => buf.write_unsigned_var_int(*v),
                GameRuleValue::Float(v) => buf.write_float_le(*v),
            }
        }

        // Experiments
        buf.write_unsigned_var_int(self.experiments.len() as u32);
        for exp in &self.experiments {
            exp.serialize(buf);
        }
        buf.write_bool(self.experiments_previously_toggled);

        buf.write_bool(self.bonus_chest_enabled);
        buf.write_bool(self.starting_with_map);
        buf.write_var_int(self.default_player_permission.id());
        buf.write_var_int(self.server_chunk_tick_range);
        buf.write_bool(self.behavior_pack_locked);
        buf.write_bool(self.resource_pack_locked);
        buf.write_bool(self.from_locked_world_template);
        buf.write_bool(self.using_msa_gamertags_only);
        buf.write_bool(self.from_world_template);
        buf.write_bool(self.world_template_option_locked);
        buf.write_bool(self.only_spawning_v1_villagers);

        if version >= 589 {
            buf.write_bool(self.disabling_personas);
            buf.write_bool(self.disabling_custom_skins);
        }

        buf.write_string(&self.vanilla_version);
        buf.write_var_int(self.limited_world_width);
        buf.write_var_int(self.limited_world_height);
        buf.write_bool(self.nether_type);

        if version >= 465 {
            self.edu_shared_uri_resource.serialize(buf);
        }

        if version >= 407 {
            buf.write_bool(self.force_experimental_gameplay.is_some());
            if let Some(val) = self.force_experimental_gameplay {
                buf.write_bool(val);
            }
        }

        if version >= 545 {
            buf.write_u8(self.chat_restriction_level.id());
            buf.write_bool(self.disabling_player_interactions);
        }

        // Level info
        buf.write_string(&self.level_id);
        buf.write_string(&self.level_name);
        buf.write_string(&self.premium_world_template_id);
        buf.write_bool(self.trial);

        // Movement settings
        buf.write_var_int(self.authoritative_movement_mode.id());
        buf.write_var_int(self.rewind_history_size);
        buf.write_bool(self.server_authoritative_block_breaking);

        buf.put_i64_le(self.current_tick);
        buf.write_var_int(self.enchantment_seed);

        // Block palette (simplified - just write empty)
        buf.write_unsigned_var_int(0); // Empty block palette for now

        // Block properties
        buf.write_unsigned_var_int(self.block_properties.len() as u32);
        for prop in &self.block_properties {
            buf.write_string(&prop.name);
            // NBT would go here
        }

        // Item definitions (deprecated v776)
        if version < 776 {
            buf.write_unsigned_var_int(0); // Empty item definitions
        }

        buf.write_string(&self.multiplayer_correlation_id);

        if version >= 407 {
            buf.write_bool(self.inventories_server_authoritative);
        }

        if version >= 440 {
            buf.write_string(&self.server_engine);
        }

        if version >= 527 {
            // Player property data (empty NBT map)
            buf.put_u8(0x00); // NBT end tag
            buf.put_i64_le(self.block_registry_checksum);
            buf.extend_from_slice(&self.world_template_id); // UUID bytes
        }

        if version >= 545 {
            buf.write_bool(self.client_side_generation_enabled);
        }

        if version >= 567 {
            buf.write_bool(self.emote_chat_muted);
        }

        if version >= 582 {
            buf.write_bool(self.block_network_ids_hashed);
        }

        if version >= 589 {
            // Network permissions (simplified)
            buf.write_bool(false); // server_auth_sounds
        }

        if version >= 685 {
            buf.write_string(&self.server_id);
            buf.write_string(&self.world_id);
            buf.write_string(&self.scenario_id);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let mut packet = Self::default();

        // Entity IDs
        packet.unique_entity_id = buf.read_var_long()?;
        packet.runtime_entity_id = buf.read_unsigned_var_long()?;
        packet.player_game_type = GameType::from_id(buf.read_var_int()?);

        // Player position
        packet.player_position = Vector3f {
            x: buf.read_float_le()?,
            y: buf.read_float_le()?,
            z: buf.read_float_le()?,
        };

        // Rotation
        packet.rotation = Vector2f {
            x: buf.read_float_le()?,
            y: buf.read_float_le()?,
        };

        // Level settings
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        packet.seed = buf.get_i64_le();
        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        packet.spawn_biome_type = SpawnBiomeType::from_id(buf.get_i16_le());
        packet.custom_biome_name = buf.read_string()?;
        packet.dimension_id = buf.read_var_int()?;
        packet.generator_id = buf.read_var_int()?;
        packet.level_game_type = GameType::from_id(buf.read_var_int()?);

        if version >= 776 {
            let _hardcore = buf.read_bool()?;
        }

        packet.difficulty = buf.read_var_int()?;
        packet.default_spawn = Vector3i::deserialize_var(buf)?;
        packet.achievements_disabled = buf.read_bool()?;

        if version >= 534 {
            let _editor_world_type = buf.read_var_int()?;
        }

        if version >= 582 {
            packet.created_in_editor = buf.read_bool()?;
            packet.exported_from_editor = buf.read_bool()?;
        }

        packet.day_cycle_stop_time = buf.read_var_int()?;
        packet.edu_edition_offers = buf.read_var_int()?;
        packet.edu_features_enabled = buf.read_bool()?;
        packet.education_production_id = buf.read_string()?;
        packet.rain_level = buf.read_float_le()?;
        packet.lightning_level = buf.read_float_le()?;
        packet.platform_locked_content_confirmed = buf.read_bool()?;
        packet.multiplayer_game = buf.read_bool()?;
        packet.broadcasting_to_lan = buf.read_bool()?;
        packet.xbl_broadcast_mode = GamePublishSetting::from_id(buf.read_var_int()?);
        packet.platform_broadcast_mode = GamePublishSetting::from_id(buf.read_var_int()?);
        packet.commands_enabled = buf.read_bool()?;
        packet.texture_packs_required = buf.read_bool()?;

        // Game rules
        let rule_count = buf.read_unsigned_var_int()? as usize;
        packet.game_rules.reserve(rule_count);
        for _ in 0..rule_count {
            let name = buf.read_string()?;
            let editable = buf.read_bool()?;
            let type_id = buf.read_unsigned_var_int()?;
            let value = match type_id {
                1 => GameRuleValue::Bool(buf.read_bool()?),
                2 => GameRuleValue::Int(buf.read_unsigned_var_int()?),
                3 => GameRuleValue::Float(buf.read_float_le()?),
                _ => return Err(ProtocolError::DeserializeError(format!("Invalid game rule type: {}", type_id))),
            };
            packet.game_rules.push(GameRuleData { name, editable, value });
        }

        // Experiments
        let exp_count = buf.read_unsigned_var_int()? as usize;
        packet.experiments.reserve(exp_count);
        for _ in 0..exp_count {
            packet.experiments.push(ExperimentData::deserialize(buf)?);
        }
        packet.experiments_previously_toggled = buf.read_bool()?;

        packet.bonus_chest_enabled = buf.read_bool()?;
        packet.starting_with_map = buf.read_bool()?;
        packet.default_player_permission = PlayerPermission::from_id(buf.read_var_int()?);
        packet.server_chunk_tick_range = buf.read_var_int()?;
        packet.behavior_pack_locked = buf.read_bool()?;
        packet.resource_pack_locked = buf.read_bool()?;
        packet.from_locked_world_template = buf.read_bool()?;
        packet.using_msa_gamertags_only = buf.read_bool()?;
        packet.from_world_template = buf.read_bool()?;
        packet.world_template_option_locked = buf.read_bool()?;
        packet.only_spawning_v1_villagers = buf.read_bool()?;

        if version >= 589 {
            packet.disabling_personas = buf.read_bool()?;
            packet.disabling_custom_skins = buf.read_bool()?;
        }

        packet.vanilla_version = buf.read_string()?;
        packet.limited_world_width = buf.read_var_int()?;
        packet.limited_world_height = buf.read_var_int()?;
        packet.nether_type = buf.read_bool()?;

        if version >= 465 {
            packet.edu_shared_uri_resource = EduSharedUriResource::deserialize(buf)?;
        }

        if version >= 407 {
            let has_force = buf.read_bool()?;
            if has_force {
                packet.force_experimental_gameplay = Some(buf.read_bool()?);
            }
        }

        if version >= 545 {
            packet.chat_restriction_level = ChatRestrictionLevel::from_id(buf.read_u8()?);
            packet.disabling_player_interactions = buf.read_bool()?;
        }

        // Level info
        packet.level_id = buf.read_string()?;
        packet.level_name = buf.read_string()?;
        packet.premium_world_template_id = buf.read_string()?;
        packet.trial = buf.read_bool()?;

        // Movement settings
        packet.authoritative_movement_mode = AuthoritativeMovementMode::from_id(buf.read_var_int()?);
        packet.rewind_history_size = buf.read_var_int()?;
        packet.server_authoritative_block_breaking = buf.read_bool()?;

        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        packet.current_tick = buf.get_i64_le();
        packet.enchantment_seed = buf.read_var_int()?;

        // Block palette (skip for now - complex NBT)
        let _block_palette_count = buf.read_unsigned_var_int()?;
        // Would need to read NBT data here

        // Block properties (skip for now)
        let block_prop_count = buf.read_unsigned_var_int()? as usize;
        for _ in 0..block_prop_count {
            let _name = buf.read_string()?;
            // Would need to read NBT here
        }

        // Item definitions
        if version < 776 {
            let _item_def_count = buf.read_unsigned_var_int()?;
            // Would need to read item definitions here
        }

        packet.multiplayer_correlation_id = buf.read_string()?;

        if version >= 407 {
            packet.inventories_server_authoritative = buf.read_bool()?;
        }

        if version >= 440 {
            packet.server_engine = buf.read_string()?;
        }

        // Skip remaining complex fields for now - would need NBT support
        // The remaining buffer would contain player properties, checksums, etc.

        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_game_type() {
        assert_eq!(GameType::from_id(0), GameType::Survival);
        assert_eq!(GameType::from_id(1), GameType::Creative);
        assert_eq!(GameType::Creative.id(), 1);
    }

    #[test]
    fn test_player_permission() {
        assert_eq!(PlayerPermission::from_id(1), PlayerPermission::Member);
        assert_eq!(PlayerPermission::Operator.id(), 2);
    }

    #[test]
    fn test_basic_packet_creation() {
        let packet = StartGamePacket::new(
            1,
            1,
            Vector3f::new(0.0, 64.0, 0.0),
            "Test World",
        );

        assert_eq!(packet.unique_entity_id, 1);
        assert_eq!(packet.runtime_entity_id, 1);
        assert_eq!(packet.level_name, "Test World");
    }

    #[test]
    fn test_vector3i() {
        let pos = Vector3i::new(100, 64, -200);

        let mut buf = BytesMut::new();
        pos.serialize_var(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = Vector3i::deserialize_var(&mut read_buf).unwrap();

        assert_eq!(decoded.x, 100);
        assert_eq!(decoded.y, 64);
        assert_eq!(decoded.z, -200);
    }

    #[test]
    fn test_experiment_data_roundtrip() {
        let exp = ExperimentData {
            name: "test_experiment".to_string(),
            enabled: true,
        };

        let mut buf = BytesMut::new();
        exp.serialize(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = ExperimentData::deserialize(&mut read_buf).unwrap();

        assert_eq!(decoded.name, "test_experiment");
        assert!(decoded.enabled);
    }

    // Note: Full roundtrip tests are limited due to NBT complexity
    // The packet structure is correct but complete serialization requires
    // proper NBT handling for block palette and player properties
}
