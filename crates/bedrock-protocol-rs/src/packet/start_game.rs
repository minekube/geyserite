//! Start game packet
//!
//! Puts the player into the world, with everything that can't change later.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/StartGamePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/StartGamePacket.java

use bytes::{Bytes, BytesMut};
use uuid::Uuid;

use super::game_rules_changed::{GameRuleData, GameRuleValue};
use crate::types::{ProtocolResult, ServerConfigurationJoinInfo, VarIntRead, VarIntWrite};
use crate::wire::{prelude::*, read_list, write_list, Codec};

wire_enum! {
    pub enum GameType {
        Survival = 0,
        Creative = 1,
        Adventure = 2,
        SurvivalViewer = 3,
        CreativeViewer = 4,
        Default = 5,
        Spectator = 6,
    }
}

wire_enum! {
    pub enum SpawnBiomeType {
        Default = 0,
        UserDefined = 1,
    }
}

wire_enum! {
    pub enum GamePublishSetting {
        NoMultiPlay = 0,
        InviteOnly = 1,
        FriendsOnly = 2,
        FriendsOfFriends = 3,
        Public = 4,
    }
}

wire_enum! {
    pub enum PlayerPermission {
        Visitor = 0,
        Member = 1,
        Operator = 2,
        Custom = 3,
    }
}

wire_enum! {
    pub enum ChatRestrictionLevel {
        None = 0,
        Dropped = 1,
        Disabled = 2,
    }
}

wire_enum! {
    pub enum WorldType {
        NonEditor = 0,
        EditorProject = 1,
        EditorTestLevel = 2,
        EditorRealmsUpload = 3,
    }
}

wire_enum! {
    pub enum EditorLevelMigrationVersion {
        Legacy = 0,
        EditorAchievements = 1,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct EduSharedUriResource {
    pub button_name: String,
    pub link_uri: String,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct ExperimentData {
    pub name: String,
    pub enabled: bool,
}

/// A custom block
#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct BlockPropertyData {
    pub name: String,
    /// A compound in network NBT
    #[wire(NetworkNbt)]
    pub nbt: Bytes,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 11, internal = true)]
pub struct StartGamePacket {
    #[wire(VarLong)]
    pub unique_entity_id: i64,
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    #[wire(VarInt)]
    pub player_game_type: GameType,
    pub player_position: Vector3f,
    pub rotation: Vector2f,

    // The settings of the level
    pub seed: i64,
    #[wire(I16Le)]
    pub spawn_biome_type: SpawnBiomeType,
    pub custom_biome_name: String,
    pub dimension_id: i32,
    pub generator_id: i32,
    #[wire(VarInt)]
    pub level_game_type: GameType,
    pub hardcore: bool,
    pub difficulty: i32,
    #[wire(BlockPos)]
    pub default_spawn: Vector3i,
    pub achievements_disabled: bool,
    #[wire(VarInt)]
    pub editor_world_type: WorldType,
    pub created_in_editor: bool,
    pub exported_from_editor: bool,
    #[since(2225)]
    #[wire(U8)]
    pub editor_level_migration_version: EditorLevelMigrationVersion,
    pub day_cycle_stop_time: i32,
    #[wire(EduOffers)]
    pub edu_edition_offers: i32,
    pub edu_features_enabled: bool,
    pub education_production_id: String,
    pub rain_level: f32,
    pub lightning_level: f32,
    pub platform_locked_content_confirmed: bool,
    pub multiplayer_game: bool,
    pub broadcasting_to_lan: bool,
    #[wire(VarInt)]
    pub xbl_broadcast_mode: GamePublishSetting,
    #[wire(VarInt)]
    pub platform_broadcast_mode: GamePublishSetting,
    pub commands_enabled: bool,
    pub texture_packs_required: bool,
    #[wire(GameRules)]
    pub game_rules: Vec<GameRuleData>,
    #[wire(LeList<Own>)]
    pub experiments: Vec<ExperimentData>,
    pub experiments_previously_toggled: bool,
    pub bonus_chest_enabled: bool,
    pub starting_with_map: bool,
    #[wire(Permission)]
    pub default_player_permission: PlayerPermission,
    #[wire(I32Le)]
    pub server_chunk_tick_range: i32,
    pub behavior_pack_locked: bool,
    pub resource_pack_locked: bool,
    pub from_locked_world_template: bool,
    pub using_msa_gamertags_only: bool,
    pub from_world_template: bool,
    pub world_template_option_locked: bool,
    pub only_spawning_v1_villagers: bool,
    pub disabling_personas: bool,
    pub disabling_custom_skins: bool,
    pub emote_chat_muted: bool,
    pub vanilla_version: String,
    #[wire(I32Le)]
    pub limited_world_width: i32,
    #[wire(I32Le)]
    pub limited_world_height: i32,
    pub nether_type: bool,
    pub edu_shared_uri_resource: EduSharedUriResource,
    pub force_experimental_gameplay: Option<bool>,
    #[wire(U8)]
    pub chat_restriction_level: ChatRestrictionLevel,
    pub disabling_player_interactions: bool,
    #[since(1001)]
    pub server_editor_connection_policy: i32,
    #[since(1001)]
    pub allow_anonymous_block_drops_in_editor_worlds: bool,

    pub level_id: String,
    pub level_name: String,
    pub premium_world_template_id: String,
    pub trial: bool,
    pub rewind_history_size: i32,
    pub server_authoritative_block_breaking: bool,
    pub current_tick: i64,
    pub enchantment_seed: i32,
    pub block_properties: Vec<BlockPropertyData>,
    pub multiplayer_correlation_id: String,
    pub inventories_server_authoritative: bool,
    pub server_engine: String,
    /// A compound in network NBT
    #[wire(NetworkNbt)]
    pub player_property_data: Vec<u8>,
    pub block_registry_checksum: i64,
    pub world_template_id: Uuid,
    pub client_side_generation_enabled: bool,
    pub block_network_ids_hashed: bool,
    /// `NetworkPermissions.serverAuthSounds`
    pub server_auth_sounds: bool,
    #[since(1001)]
    #[until(2168)]
    pub logging_chat: bool,
    #[wire(Opt<JoinInfo>)]
    pub server_configuration_join_info: Option<ServerConfigurationJoinInfo>,
    pub server_id: String,
    pub scenario_id: String,
    pub world_id: String,
    pub owner_id: String,
}

pub(super) struct EduOffers;
impl Codec<i32> for EduOffers {
    fn write(value: &i32, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2168 {
            buf.write_unsigned_var_int(*value as u32);
        } else {
            buf.write_var_int(*value);
        }
        Ok(())
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<i32> {
        if version >= 2168 {
            Ok(buf.read_unsigned_var_int()? as i32)
        } else {
            buf.read_var_int()
        }
    }
}

pub(super) struct Permission;
impl Codec<PlayerPermission> for Permission {
    fn write(value: &PlayerPermission, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2168 {
            crate::wire::U8::write(value, buf, version)
        } else {
            crate::wire::VarInt::write(value, buf, version)
        }
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<PlayerPermission> {
        if version >= 2168 {
            crate::wire::U8::read(buf, version)
        } else {
            crate::wire::VarInt::read(buf, version)
        }
    }
}

/// Here a number is a varint before 2168. `writeGameRuleInStartGame`
pub(super) struct GameRules;
impl Codec<Vec<GameRuleData>> for GameRules {
    fn write(value: &Vec<GameRuleData>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        write_list(buf, value, |buf, rule| match rule.value {
            GameRuleValue::Int(value) if version < 2168 => {
                buf.write_string(&rule.name);
                buf.write_bool(rule.editable);
                buf.write_unsigned_var_int(2);
                buf.write_var_int(value as i32);
                Ok(())
            }
            _ => rule.write(buf, version),
        })
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<GameRuleData>> {
        read_list(buf, |buf| {
            if version >= 2168 {
                return GameRuleData::read(buf, version);
            }
            let (name, editable) = (buf.read_string()?, buf.read_bool()?);
            let value = if buf.first() == Some(&2) {
                buf.read_unsigned_var_int()?;
                GameRuleValue::Int(buf.read_var_int()? as u32)
            } else {
                GameRuleValue::read(buf, version)?
            };
            Ok(GameRuleData { name, editable, value })
        })
    }
}

/// Version 924 only has a boolean for what comes later.
pub(super) struct JoinInfo;
impl Codec<ServerConfigurationJoinInfo> for JoinInfo {
    fn write(value: &ServerConfigurationJoinInfo, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 944 {
            value.write(buf, version)
        } else {
            false.write(buf, version)
        }
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<ServerConfigurationJoinInfo> {
        if version >= 944 {
            return ServerConfigurationJoinInfo::read(buf, version);
        }
        buf.read_bool()?;
        Ok(Default::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;

    fn bytes(packet: &StartGamePacket, version: i32) -> Vec<u8> {
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        assert_eq!(&StartGamePacket::deserialize(&mut buf.clone().freeze(), version).unwrap(), packet);
        buf.to_vec()
    }

    fn part_of(bytes: &[u8], part: &[u8]) -> bool {
        bytes.windows(part.len()).any(|window| window == part)
    }

    #[test]
    fn the_settings_of_the_level_changed_in_2168() {
        let packet = StartGamePacket {
            edu_edition_offers: 1,
            education_production_id: "edu".into(),
            game_rules: vec![GameRuleData::int_rule("i", 7), GameRuleData::bool_rule("b", true)],
            experiments: vec![ExperimentData { name: "e".into(), enabled: true }],
            default_player_permission: PlayerPermission::Operator,
            server_chunk_tick_range: 9,
            player_property_data: vec![10, 0, 0],
            ..Default::default()
        };
        let old = bytes(&packet, 1001);
        assert!(part_of(&old, b"\x02\0\x03edu"));
        assert!(part_of(&old, b"\x02\x01i\0\x02\x0e\x01b\0\x01\x01\x01\0\0\0\x01e\x01\0\0\0\x04\x09\0\0\0"));
        let new = bytes(&packet, 2168);
        assert!(part_of(&new, b"\x01\0\x03edu"));
        assert!(part_of(&new, b"\x02\x01i\0\x02\x07\0\0\0\x01b\0\x01\x01\x01\0\0\0\x01e\x01\0\0\0\x02\x09\0\0\0"));
    }

    #[test]
    fn the_end_has_the_server() {
        let mut packet = StartGamePacket {
            player_property_data: vec![10, 0, 0],
            server_id: "s".into(),
            scenario_id: "c".into(),
            world_id: "w".into(),
            owner_id: "o".into(),
            ..Default::default()
        };
        assert!(bytes(&packet, 924).ends_with(b"\0\0\x01s\x01c\x01w\x01o"));
        // whether the server logs the chat, only for a while
        assert_eq!(bytes(&packet, 1001).len(), bytes(&packet, 2168).len() + 1);
        assert_eq!(bytes(&packet, 2225).len(), bytes(&packet, 2168).len() + 1);

        packet.server_configuration_join_info = Some(Default::default());
        assert!(bytes(&packet, 924).ends_with(b"\0\x01\0\x01s\x01c\x01w\x01o"));
        assert!(bytes(&packet, 944).ends_with(b"\0\x01\0\0\0\x01s\x01c\x01w\x01o"));
        assert!(bytes(&packet, 2259).ends_with(b"\0\x01\0\0\0\0\x01s\x01c\x01w\x01o"));
    }
}
