//! Start game packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/StartGamePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/StartGamePacket.java
//!
//! This is the most complex packet in the Bedrock protocol with 80+ fields.
//! Serializers exist for many versions, including v924/v944/v1001.
//!
//! Packet ID: 11
//!
//! ## Version-specific NetworkPermissions handling
//!
//! - v589-826: NetworkPermissions only (server_auth_sounds boolean)
//! - v827-897: tick_death_systems_enabled THEN NetworkPermissions
//! - v898+: NetworkPermissions only (tick_death_systems_enabled removed)

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::game_rules_changed::{GameRuleData, GameRuleValue};
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite, Vector2f, Vector3f, Vector3i};
use crate::types::nbt::{read_network_nbt_compound_raw, write_network_nbt_compound_raw};
use uuid::Uuid;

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

/// Ported from Cloudburst's `WorldType`; v671+ writes this ordinal as a VarInt.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum WorldType {
    #[default]
    NonEditor = 0,
    EditorProject = 1,
    EditorTestLevel = 2,
    EditorRealmsUpload = 3,
}

impl WorldType {
    fn from_id(id: i32) -> Result<Self, ProtocolError> {
        match id {
            0 => Ok(Self::NonEditor),
            1 => Ok(Self::EditorProject),
            2 => Ok(Self::EditorTestLevel),
            3 => Ok(Self::EditorRealmsUpload),
            _ => Err(ProtocolError::InvalidEnumValue(id)),
        }
    }

    fn id(self) -> i32 {
        self as i32
    }
}

/// v944 StartGame server-join configuration, ported from Cloudburst data models/helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatheringsConfigurationJoinInfo {
    pub experience_id: Uuid,
    pub experience_name: String,
    pub world_id: Uuid,
    pub world_name: String,
    pub creator_id: String,
    pub target_id: Uuid,
    pub scenario_id: String,
    pub server_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientStoreEntrypointConfiguration {
    pub store_id: String,
    pub store_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceConfiguration {
    pub experience_name: Option<String>,
    pub world_name: Option<String>,
    pub rich_presence_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerConfigurationJoinInfo {
    pub gatherings_configuration_join_info: Option<GatheringsConfigurationJoinInfo>,
    pub client_store_entrypoint_configuration: Option<ClientStoreEntrypointConfiguration>,
    pub presence_configuration: Option<PresenceConfiguration>,
}

fn write_optional<T>(
    buf: &mut BytesMut,
    value: &Option<T>,
    write_value: impl FnOnce(&mut BytesMut, &T) -> Result<(), ProtocolError>,
) -> Result<(), ProtocolError> {
    buf.write_bool(value.is_some());
    if let Some(value) = value {
        write_value(buf, value)?;
    }
    Ok(())
}

fn read_optional<T>(
    buf: &mut Bytes,
    read_value: impl FnOnce(&mut Bytes) -> Result<T, ProtocolError>,
) -> Result<Option<T>, ProtocolError> {
    if buf.read_bool()? {
        Ok(Some(read_value(buf)?))
    } else {
        Ok(None)
    }
}

/// Ported from: `BaseBedrockCodecHelper.writeGatheringsConfiguration`. Reused by `TransferPacket`
/// (v2168+), which shares this exact sub-structure - see `crate::packet::transfer`.
pub(crate) fn write_gatherings_configuration(
    buf: &mut BytesMut,
    configuration: &GatheringsConfigurationJoinInfo,
) -> Result<(), ProtocolError> {
    buf.write_uuid(&configuration.experience_id);
    buf.write_string(&configuration.experience_name);
    buf.write_uuid(&configuration.world_id);
    buf.write_string(&configuration.world_name);
    buf.write_string(&configuration.creator_id);
    buf.write_uuid(&configuration.target_id);
    buf.write_string(&configuration.scenario_id);
    buf.write_string(&configuration.server_id);
    Ok(())
}

pub(crate) fn read_gatherings_configuration(
    buf: &mut Bytes,
) -> Result<GatheringsConfigurationJoinInfo, ProtocolError> {
    Ok(GatheringsConfigurationJoinInfo {
        experience_id: buf.read_uuid()?,
        experience_name: buf.read_string()?,
        world_id: buf.read_uuid()?,
        world_name: buf.read_string()?,
        creator_id: buf.read_string()?,
        target_id: buf.read_uuid()?,
        scenario_id: buf.read_string()?,
        server_id: buf.read_string()?,
    })
}

fn write_presence_configuration(
    buf: &mut BytesMut,
    version: i32,
    configuration: &PresenceConfiguration,
) -> Result<(), ProtocolError> {
    if version >= 1001 {
        write_optional(buf, &configuration.experience_name, |buf, value| {
            buf.write_string(value);
            Ok(())
        })?;
        write_optional(buf, &configuration.world_name, |buf, value| {
            buf.write_string(value);
            Ok(())
        })?;
        buf.write_string(&configuration.rich_presence_id);
    } else {
        let experience_name = configuration.experience_name.as_deref().ok_or_else(|| {
            ProtocolError::SerializeError(
                "v944-v975 presence configuration requires an experience name".into(),
            )
        })?;
        let world_name = configuration.world_name.as_deref().ok_or_else(|| {
            ProtocolError::SerializeError(
                "v944-v975 presence configuration requires a world name".into(),
            )
        })?;
        buf.write_string(experience_name);
        buf.write_string(world_name);
    }
    Ok(())
}

fn read_presence_configuration(
    buf: &mut Bytes,
    version: i32,
) -> Result<PresenceConfiguration, ProtocolError> {
    if version >= 1001 {
        Ok(PresenceConfiguration {
            experience_name: read_optional(buf, |buf| buf.read_string())?,
            world_name: read_optional(buf, |buf| buf.read_string())?,
            rich_presence_id: buf.read_string()?,
        })
    } else {
        Ok(PresenceConfiguration {
            experience_name: Some(buf.read_string()?),
            world_name: Some(buf.read_string()?),
            rich_presence_id: String::new(),
        })
    }
}

fn write_server_configuration_join_info(
    buf: &mut BytesMut,
    version: i32,
    configuration: &Option<ServerConfigurationJoinInfo>,
) -> Result<(), ProtocolError> {
    write_optional(buf, configuration, |buf, configuration| {
        if version < 944 {
            // v924's extensibility marker has no payload yet.
            buf.write_bool(false);
            return Ok(());
        }
        write_optional(
            buf,
            &configuration.gatherings_configuration_join_info,
            write_gatherings_configuration,
        )?;
        write_optional(
            buf,
            &configuration.client_store_entrypoint_configuration,
            |buf, store| {
                buf.write_string(&store.store_id);
                buf.write_string(&store.store_name);
                Ok(())
            },
        )?;
        write_optional(buf, &configuration.presence_configuration, |buf, presence| {
            write_presence_configuration(buf, version, presence)
        })
    })
}

fn read_server_configuration_join_info(
    buf: &mut Bytes,
    version: i32,
) -> Result<Option<ServerConfigurationJoinInfo>, ProtocolError> {
    read_optional(buf, |buf| {
        if version < 944 {
            // v924's extensibility marker has no payload yet.
            let _reserved = buf.read_bool()?;
            return Ok(ServerConfigurationJoinInfo::default());
        }
        Ok(ServerConfigurationJoinInfo {
            gatherings_configuration_join_info: read_optional(buf, read_gatherings_configuration)?,
            client_store_entrypoint_configuration: read_optional(buf, |buf| {
                Ok(ClientStoreEntrypointConfiguration {
                    store_id: buf.read_string()?,
                    store_name: buf.read_string()?,
                })
            })?,
            presence_configuration: read_optional(buf, |buf| {
                read_presence_configuration(buf, version)
            })?,
        })
    })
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

/// Network permissions
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/NetworkPermissions.java
/// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/NetworkPermissions.java
///
/// Added in v589.
#[derive(Debug, Clone, Default)]
pub struct NetworkPermissions {
    pub server_auth_sounds: bool,
}

impl NetworkPermissions {
    /// Default network permissions with server_auth_sounds disabled.
    pub const DEFAULT: Self = Self {
        server_auth_sounds: false,
    };

    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_bool(self.server_auth_sounds);
    }

    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        Ok(Self {
            server_auth_sounds: buf.read_bool()?,
        })
    }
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockPropertyData {
    pub name: String,
    /// NBT data for block properties (raw bytes)
    pub nbt: Vec<u8>,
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
    pub hardcore: bool,
    pub difficulty: i32,
    pub default_spawn: Vector3i,
    pub achievements_disabled: bool,
    pub editor_world_type: WorldType,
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
    pub disabling_player_interactions: bool,          // v545+
    pub disabling_personas: bool,                     // v545+
    pub disabling_custom_skins: bool,                 // v545+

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
    pub server_engine: String,                  // v440+
    /// Player property NBT data (raw bytes, v527+)
    pub player_property_data: Vec<u8>,
    pub block_registry_checksum: i64,         // v475+
    pub world_template_id: [u8; 16],          // v527+ (UUID as bytes)
    pub client_side_generation_enabled: bool, // v545+
    pub emote_chat_muted: bool,               // v567+
    pub block_network_ids_hashed: bool,       // v582+
    pub created_in_editor: bool,              // v582+
    pub exported_from_editor: bool,           // v582+

    // Game rules
    pub game_rules: Vec<GameRuleData>,

    // v589+ additions
    pub network_permissions: NetworkPermissions,

    // v685+ additions
    pub server_id: String,
    pub world_id: String,
    pub scenario_id: String,

    // v818+ additions
    pub owner_id: String,

    // v827+ additions (NOTE: removed in v898, see serialization)
    pub tick_death_systems_enabled: bool,

    // v924+ additions
    pub server_configuration_join_info: Option<ServerConfigurationJoinInfo>,

    // v1001+ additions
    pub server_editor_connection_policy: i32,
    pub allow_anonymous_block_drops_in_editor_worlds: bool,
    pub logging_chat: bool,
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

        if version >= 671 {
            buf.write_bool(self.hardcore);
        }

        buf.write_var_int(self.difficulty);
        self.default_spawn.serialize_block_position(buf, version);
        buf.write_bool(self.achievements_disabled);

        if version >= 671 {
            buf.write_var_int(self.editor_world_type.id());
        } else if version >= 534 {
            // v534-670: Editor world type as boolean
            buf.write_bool(false);
        }

        if version >= 582 {
            buf.write_bool(self.created_in_editor);
            buf.write_bool(self.exported_from_editor);
        }

        buf.write_var_int(self.day_cycle_stop_time);
        if version >= 2168 {
            buf.write_unsigned_var_int(self.edu_edition_offers as u32);
        } else {
            buf.write_var_int(self.edu_edition_offers);
        }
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

        // Game rules (writeGameRuleInStartGame for v671+/v844+)
        // v844+: Int values use zigzag VarInt (VarInts.writeInt)
        // v440-v843: Int values use unsigned VarInt (VarInts.writeUnsignedInt)
        buf.write_unsigned_var_int(self.game_rules.len() as u32);
        for rule in &self.game_rules {
            buf.write_string(&rule.name);
            buf.write_bool(rule.editable);
            buf.write_unsigned_var_int(rule.value.type_id());
            match &rule.value {
                GameRuleValue::Bool(v) => buf.write_bool(*v),
                GameRuleValue::Int(v) => {
                    if version >= 844 {
                        buf.write_var_int(*v as i32);
                    } else {
                        buf.write_unsigned_var_int(*v);
                    }
                }
                GameRuleValue::Float(v) => buf.write_float_le(*v),
            }
        }

        // Experiments - count is i32 LE (not VarInt)
        // See BedrockCodecHelper_v419.writeExperiments(): buffer.writeIntLE(experiments.size())
        buf.put_i32_le(self.experiments.len() as i32);
        for exp in &self.experiments {
            exp.serialize(buf);
        }
        buf.write_bool(self.experiments_previously_toggled);

        buf.write_bool(self.bonus_chest_enabled);
        buf.write_bool(self.starting_with_map);
        if version >= 2168 {
            buf.put_u8(self.default_player_permission.id() as u8);
        } else {
            buf.write_var_int(self.default_player_permission.id());
        }
        buf.put_i32_le(self.server_chunk_tick_range);
        buf.write_bool(self.behavior_pack_locked);
        buf.write_bool(self.resource_pack_locked);
        buf.write_bool(self.from_locked_world_template);
        buf.write_bool(self.using_msa_gamertags_only);
        buf.write_bool(self.from_world_template);
        buf.write_bool(self.world_template_option_locked);
        buf.write_bool(self.only_spawning_v1_villagers);

        if version >= 544 {
            buf.write_bool(self.disabling_personas);
            buf.write_bool(self.disabling_custom_skins);
        }
        if version >= 567 {
            buf.write_bool(self.emote_chat_muted);
        }

        buf.write_string(&self.vanilla_version);
        buf.put_i32_le(self.limited_world_width);
        buf.put_i32_le(self.limited_world_height);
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

        if version >= 544 {
            buf.write_u8(self.chat_restriction_level.id());
            buf.write_bool(self.disabling_player_interactions);
        }

        if version >= 1001 {
            buf.write_var_int(self.server_editor_connection_policy);
            buf.write_bool(self.allow_anonymous_block_drops_in_editor_worlds);
        }

        // v685-v923: telemetry strings in level settings
        // v924+: moved to ServerTelemetryData at end of packet
        if version >= 685 && version < 924 {
            buf.write_string(&self.server_id);
            buf.write_string(&self.world_id);
            buf.write_string(&self.scenario_id);
        }

        // v818-v923: owner_id in level settings
        if version >= 818 && version < 924 {
            buf.write_string(&self.owner_id);
        }

        // Level info
        buf.write_string(&self.level_id);
        buf.write_string(&self.level_name);
        buf.write_string(&self.premium_world_template_id);
        buf.write_bool(self.trial);

        // Movement settings (writeSyncedPlayerMovementSettings)
        // v428-v817: authoritativeMovementMode + rewindHistorySize + serverAuthoritativeBlockBreaking
        // v818+: rewindHistorySize + serverAuthoritativeBlockBreaking (authoritativeMovementMode removed)
        if version < 818 {
            buf.write_var_int(self.authoritative_movement_mode.id());
        }
        buf.write_var_int(self.rewind_history_size);
        buf.write_bool(self.server_authoritative_block_breaking);

        buf.put_i64_le(self.current_tick);
        buf.write_var_int(self.enchantment_seed);

        // Block palette handling is version-dependent:
        // v388: writes full block palette via helper.writeTag()
        // v419+: block palette REMOVED, replaced with block_properties array
        if version >= 419 {
            // v419+: Block properties only (custom blocks - empty for vanilla)
            buf.write_unsigned_var_int(self.block_properties.len() as u32);
            for prop in &self.block_properties {
                buf.write_string(&prop.name);
                write_network_nbt_compound_raw(buf, &prop.nbt);
            }
        } else {
            // v388: Write full block palette as network NBT
            if self.block_palette_nbt.is_empty() {
                buf.put_u8(9); // TAG_List
                buf.put_u8(0); // Empty name (VarInt 0)
                buf.put_u8(10); // TAG_Compound elements
                buf.put_i32_le(0); // 0 elements
            } else {
                buf.extend_from_slice(&self.block_palette_nbt);
            }
        }

        // Item definitions (deprecated v776, removed entirely)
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
            write_network_nbt_compound_raw(buf, &self.player_property_data);
            buf.put_i64_le(self.block_registry_checksum);
            buf.extend_from_slice(&self.world_template_id); // UUID bytes
        }

        if version >= 544 {
            buf.write_bool(self.client_side_generation_enabled);
        }

        if version >= 582 {
            buf.write_bool(self.block_network_ids_hashed);
        }

        // Network permissions handling (version-specific)
        // - v589-826: write only NetworkPermissions
        // - v827-897: write tick_death_systems_enabled THEN NetworkPermissions
        // - v898+: write only NetworkPermissions (tick_death_systems_enabled removed)
        if version >= 589 {
            if version >= 827 && version < 898 {
                // v827-897: tick_death_systems_enabled comes before network_permissions
                buf.write_bool(self.tick_death_systems_enabled);
            }
            self.network_permissions.serialize(buf);
            // v2168 (`StartGameSerializer_v2168.writeBeforeNetworkPermissions`) removes
            // `loggingChat` again after its v1001 addition.
            if (1001..2168).contains(&version) {
                buf.write_bool(self.logging_chat);
            }
        }

        // v924+ additions: server join information and telemetry data.
        if version >= 924 {
            write_server_configuration_join_info(buf, version, &self.server_configuration_join_info)?;
            buf.write_string(&self.server_id);
            buf.write_string(&self.scenario_id);
            buf.write_string(&self.world_id);
            buf.write_string(&self.owner_id);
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

        if version >= 671 {
            packet.hardcore = buf.read_bool()?;
        }

        packet.difficulty = buf.read_var_int()?;
        packet.default_spawn = Vector3i::deserialize_block_position(buf, version)?;
        packet.achievements_disabled = buf.read_bool()?;

        if version >= 671 {
            packet.editor_world_type = WorldType::from_id(buf.read_var_int()?)?;
        } else if version >= 534 {
            // v534-v670 encoded editor world state as a boolean. The later
            // enum has no one-to-one representation beyond the default.
            let _is_editor_world = buf.read_bool()?;
        }

        if version >= 582 {
            packet.created_in_editor = buf.read_bool()?;
            packet.exported_from_editor = buf.read_bool()?;
        }

        packet.day_cycle_stop_time = buf.read_var_int()?;
        packet.edu_edition_offers = if version >= 2168 {
            buf.read_unsigned_var_int()? as i32
        } else {
            buf.read_var_int()?
        };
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
                2 => GameRuleValue::Int(if version >= 844 {
                    buf.read_var_int()? as u32
                } else {
                    buf.read_unsigned_var_int()?
                }),
                3 => GameRuleValue::Float(buf.read_float_le()?),
                _ => {
                    return Err(ProtocolError::DeserializeError(format!(
                        "Invalid game rule type: {type_id}"
                    )))
                }
            };
            packet.game_rules.push(GameRuleData {
                name,
                editable,
                value,
            });
        }

        // Experiments
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let exp_count = buf.get_i32_le() as usize;
        packet.experiments.reserve(exp_count);
        for _ in 0..exp_count {
            packet.experiments.push(ExperimentData::deserialize(buf)?);
        }
        packet.experiments_previously_toggled = buf.read_bool()?;

        packet.bonus_chest_enabled = buf.read_bool()?;
        packet.starting_with_map = buf.read_bool()?;
        packet.default_player_permission = PlayerPermission::from_id(if version >= 2168 {
            if !buf.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            i32::from(buf.get_u8())
        } else {
            buf.read_var_int()?
        });
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        packet.server_chunk_tick_range = buf.get_i32_le();
        packet.behavior_pack_locked = buf.read_bool()?;
        packet.resource_pack_locked = buf.read_bool()?;
        packet.from_locked_world_template = buf.read_bool()?;
        packet.using_msa_gamertags_only = buf.read_bool()?;
        packet.from_world_template = buf.read_bool()?;
        packet.world_template_option_locked = buf.read_bool()?;
        packet.only_spawning_v1_villagers = buf.read_bool()?;

        if version >= 544 {
            packet.disabling_personas = buf.read_bool()?;
            packet.disabling_custom_skins = buf.read_bool()?;
        }
        if version >= 567 {
            packet.emote_chat_muted = buf.read_bool()?;
        }

        packet.vanilla_version = buf.read_string()?;
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        packet.limited_world_width = buf.get_i32_le();
        packet.limited_world_height = buf.get_i32_le();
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

        if version >= 544 {
            packet.chat_restriction_level = ChatRestrictionLevel::from_id(buf.read_u8()?);
            packet.disabling_player_interactions = buf.read_bool()?;
        }

        if version >= 1001 {
            packet.server_editor_connection_policy = buf.read_var_int()?;
            packet.allow_anonymous_block_drops_in_editor_worlds = buf.read_bool()?;
        }

        // v685-v923: telemetry strings in level settings
        // v924+: moved to ServerTelemetryData at end of packet
        if version >= 685 && version < 924 {
            packet.server_id = buf.read_string()?;
            packet.world_id = buf.read_string()?;
            packet.scenario_id = buf.read_string()?;
        }

        // v818-v923: owner_id in level settings
        if version >= 818 && version < 924 {
            packet.owner_id = buf.read_string()?;
        }

        // Level info
        packet.level_id = buf.read_string()?;
        packet.level_name = buf.read_string()?;
        packet.premium_world_template_id = buf.read_string()?;
        packet.trial = buf.read_bool()?;

        // Movement settings
        if version < 818 {
            packet.authoritative_movement_mode =
                AuthoritativeMovementMode::from_id(buf.read_var_int()?);
        }
        packet.rewind_history_size = buf.read_var_int()?;
        packet.server_authoritative_block_breaking = buf.read_bool()?;

        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        packet.current_tick = buf.get_i64_le();
        packet.enchantment_seed = buf.read_var_int()?;

        if version >= 419 {
            let block_prop_count = buf.read_unsigned_var_int()? as usize;
            packet.block_properties.reserve(block_prop_count);
            for _ in 0..block_prop_count {
                packet.block_properties.push(BlockPropertyData {
                    name: buf.read_string()?,
                    nbt: read_network_nbt_compound_raw(buf)?,
                });
            }
        } else {
            packet.block_palette_nbt = read_network_nbt_compound_raw(buf)?;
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

        if version >= 527 {
            packet.player_property_data = read_network_nbt_compound_raw(buf)?;
            if buf.remaining() < 24 {
                return Err(ProtocolError::BufferUnderflow);
            }
            packet.block_registry_checksum = buf.get_i64_le();
            buf.copy_to_slice(&mut packet.world_template_id);
        }

        if version >= 544 {
            packet.client_side_generation_enabled = buf.read_bool()?;
        }

        if version >= 582 {
            packet.block_network_ids_hashed = buf.read_bool()?;
        }

        // Network permissions handling (version-specific)
        // - v589-826: read only NetworkPermissions
        // - v827-897: read tick_death_systems_enabled THEN NetworkPermissions
        // - v898+: read only NetworkPermissions (tick_death_systems_enabled removed)
        if version >= 589 {
            if version >= 827 && version < 898 {
                // v827-897: tick_death_systems_enabled comes before network_permissions
                packet.tick_death_systems_enabled = buf.read_bool()?;
            }
            packet.network_permissions = NetworkPermissions::deserialize(buf)?;
            if (1001..2168).contains(&version) {
                packet.logging_chat = buf.read_bool()?;
            }
        }

        // v924+ additions: server join information and telemetry data
        if version >= 924 {
            packet.server_configuration_join_info = read_server_configuration_join_info(buf, version)?;
            packet.server_id = buf.read_string()?;
            packet.scenario_id = buf.read_string()?;
            packet.world_id = buf.read_string()?;
            packet.owner_id = buf.read_string()?;
        }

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
        let packet = StartGamePacket::new(1, 1, Vector3f::new(0.0, 64.0, 0.0), "Test World");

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

    #[test]
    fn test_network_permissions_roundtrip() {
        let perms = NetworkPermissions {
            server_auth_sounds: true,
        };

        let mut buf = BytesMut::new();
        perms.serialize(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = NetworkPermissions::deserialize(&mut read_buf).unwrap();

        assert!(decoded.server_auth_sounds);
    }

    #[test]
    fn test_network_permissions_default() {
        let perms = NetworkPermissions::DEFAULT;
        assert!(!perms.server_auth_sounds);
    }

    fn packet_with_server_join_info() -> StartGamePacket {
        StartGamePacket {
            unique_entity_id: -7,
            runtime_entity_id: 13,
            player_game_type: GameType::Creative,
            player_position: Vector3f::new(1.5, 64.0, -2.5),
            rotation: Vector2f::new(90.0, 15.0),
            seed: 99,
            custom_biome_name: "test:biome".to_string(),
            dimension_id: -1,
            generator_id: 2,
            level_game_type: GameType::Adventure,
            hardcore: true,
            difficulty: 3,
            default_spawn: Vector3i::new(-3, 70, 8),
            achievements_disabled: true,
            editor_world_type: WorldType::EditorTestLevel,
            day_cycle_stop_time: -1,
            edu_edition_offers: 2,
            edu_features_enabled: true,
            education_production_id: "edu".to_string(),
            rain_level: 0.25,
            lightning_level: 0.5,
            platform_locked_content_confirmed: true,
            multiplayer_game: true,
            broadcasting_to_lan: true,
            xbl_broadcast_mode: GamePublishSetting::FriendsOnly,
            platform_broadcast_mode: GamePublishSetting::Public,
            commands_enabled: true,
            texture_packs_required: true,
            game_rules: vec![GameRuleData::int_rule("randomTickSpeed", 7)],
            experiments: vec![ExperimentData {
                name: "data_driven_items".to_string(),
                enabled: true,
            }],
            experiments_previously_toggled: true,
            bonus_chest_enabled: true,
            starting_with_map: true,
            default_player_permission: PlayerPermission::Operator,
            server_chunk_tick_range: 8,
            behavior_pack_locked: true,
            resource_pack_locked: true,
            from_locked_world_template: true,
            using_msa_gamertags_only: true,
            from_world_template: true,
            world_template_option_locked: true,
            only_spawning_v1_villagers: true,
            disabling_personas: true,
            disabling_custom_skins: true,
            emote_chat_muted: true,
            vanilla_version: "1.26.30".to_string(),
            limited_world_width: 512,
            limited_world_height: 256,
            nether_type: true,
            edu_shared_uri_resource: EduSharedUriResource {
                button_name: "Learn".to_string(),
                link_uri: "https://example.invalid".to_string(),
            },
            force_experimental_gameplay: Some(true),
            chat_restriction_level: ChatRestrictionLevel::Dropped,
            disabling_player_interactions: true,
            level_id: "level-id".to_string(),
            level_name: "Level name".to_string(),
            premium_world_template_id: "template".to_string(),
            trial: true,
            rewind_history_size: 4,
            server_authoritative_block_breaking: true,
            current_tick: 1_000,
            enchantment_seed: 42,
            block_properties: vec![BlockPropertyData {
                name: "test:block".to_string(),
                nbt: vec![10, 0, 0],
            }],
            multiplayer_correlation_id: "correlation".to_string(),
            inventories_server_authoritative: true,
            server_engine: "Geyserite".to_string(),
            player_property_data: vec![10, 0, 0],
            block_registry_checksum: -12,
            world_template_id: [9; 16],
            client_side_generation_enabled: true,
            block_network_ids_hashed: true,
            network_permissions: NetworkPermissions {
                server_auth_sounds: true,
            },
            server_id: "server".to_string(),
            scenario_id: "scenario".to_string(),
            world_id: "world".to_string(),
            owner_id: "owner".to_string(),
            server_configuration_join_info: Some(ServerConfigurationJoinInfo {
                gatherings_configuration_join_info: Some(GatheringsConfigurationJoinInfo {
                    experience_id: Uuid::from_u128(1),
                    experience_name: "experience".to_string(),
                    world_id: Uuid::from_u128(2),
                    world_name: "world".to_string(),
                    creator_id: "creator".to_string(),
                    target_id: Uuid::from_u128(3),
                    scenario_id: "scenario".to_string(),
                    server_id: "server".to_string(),
                }),
                client_store_entrypoint_configuration: Some(ClientStoreEntrypointConfiguration {
                    store_id: "store".to_string(),
                    store_name: "Store Name".to_string(),
                }),
                presence_configuration: Some(PresenceConfiguration {
                    experience_name: Some("presence experience".to_string()),
                    world_name: Some("presence world".to_string()),
                    rich_presence_id: "rich-presence".to_string(),
                }),
            }),
            server_editor_connection_policy: -7,
            allow_anonymous_block_drops_in_editor_worlds: true,
            logging_chat: true,
            ..Default::default()
        }
    }

    #[test]
    fn v1001_roundtrip_preserves_new_level_and_join_fields() {
        let packet = packet_with_server_join_info();
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 1001).unwrap();

        let mut input = bytes.freeze();
        let decoded = StartGamePacket::deserialize(&mut input, 1001).unwrap();
        assert!(input.is_empty());
        assert!(decoded.hardcore);
        assert_eq!(decoded.editor_world_type, WorldType::EditorTestLevel);
        assert_eq!(decoded.block_properties, packet.block_properties);
        assert_eq!(decoded.player_property_data, packet.player_property_data);
        assert_eq!(decoded.server_configuration_join_info, packet.server_configuration_join_info);
        assert_eq!(decoded.server_editor_connection_policy, -7);
        assert!(decoded.allow_anonymous_block_drops_in_editor_worlds);
        assert!(decoded.logging_chat);
    }

    #[test]
    fn v2168_removes_logging_chat() {
        // v2168 (`StartGameSerializer_v2168.writeBeforeNetworkPermissions`) drops `loggingChat`
        // again after its v1001 addition; all other v1001+ fields are unaffected.
        let packet = packet_with_server_join_info();
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 2168).unwrap();

        let mut input = bytes.freeze();
        let decoded = StartGamePacket::deserialize(&mut input, 2168).unwrap();
        assert!(input.is_empty());
        assert_eq!(decoded.server_editor_connection_policy, -7);
        assert!(decoded.allow_anonymous_block_drops_in_editor_worlds);
        assert!(!decoded.logging_chat);
        assert_eq!(decoded.server_configuration_join_info, packet.server_configuration_join_info);
    }

    #[test]
    fn v975_excludes_v1001_start_game_fields() {
        let packet = packet_with_server_join_info();
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 975).unwrap();

        let mut input = bytes.freeze();
        let decoded = StartGamePacket::deserialize(&mut input, 975).unwrap();
        assert!(input.is_empty());
        assert_eq!(decoded.server_editor_connection_policy, 0);
        assert!(!decoded.allow_anonymous_block_drops_in_editor_worlds);
        assert!(!decoded.logging_chat);
        let presence = decoded
            .server_configuration_join_info
            .as_ref()
            .and_then(|info| info.presence_configuration.as_ref())
            .unwrap();
        assert_eq!(presence.experience_name.as_deref(), Some("presence experience"));
        assert_eq!(presence.world_name.as_deref(), Some("presence world"));
        assert!(presence.rich_presence_id.is_empty());
    }
}
