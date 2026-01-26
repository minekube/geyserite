//! Event packet
//!
//! Sent to notify the client about various game events.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EventPacket.java
//!
//! Serializers: v291, v332, v340, v354, v471, v589, v671, v685, v898
//!
//! Packet ID: 65
//!
//! Tier 2 packet: Complex polymorphic EventData with many event types.
//!
//! Version history:
//! - v291: Initial with core event types
//! - v332: Added MobBorn event
//! - v340: Added pet_entity_type to PetDied
//! - v354: Added in_raid to PlayerDied
//! - v471: Added more event types
//! - v589: Added CarefulRestoration event
//! - v671: EntityInteract now includes interacted_entity_id
//! - v685: Added ItemUsedEvent
//! - v898: Serialize/deserialize writes event type ordinal twice (signed + unsigned)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Event data types
///
/// Matches Java: org/cloudburstmc/protocol/bedrock/data/event/EventDataType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum EventDataType {
    AchievementAwarded = 0,
    EntityInteract = 1,
    PortalBuilt = 2,
    PortalUsed = 3,
    MobKilled = 4,
    CauldronUsed = 5,
    PlayerDied = 6,
    BossKilled = 7,
    AgentCommand = 8,
    AgentCreated = 9,
    PatternRemoved = 10,
    SlashCommandExecuted = 11,
    FishBucketed = 12,
    MobBorn = 13,
    PetDied = 14,
    CauldronInteract = 15,
    ComposterInteract = 16,
    BellUsed = 17,
    EntityDefinitionTrigger = 18,
    RaidUpdate = 19,
    MovementAnomaly = 20,
    MovementCorrected = 21,
    ExtractHoney = 22,
    TargetBlockHit = 23,
    PiglinBarter = 24,
    CopperWaxedOrUnwaxed = 25,
    CodeBuilderAction = 26,
    CodeBuilderScoreboard = 27,
    StriderRiddenInLavaInOverworld = 28,
    SneakCloseToSculkSensor = 29,
    /// @since v589
    CarefulRestoration = 30,
    /// @since v685
    ItemUsedEvent = 31,
}

impl EventDataType {
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::AchievementAwarded),
            1 => Some(Self::EntityInteract),
            2 => Some(Self::PortalBuilt),
            3 => Some(Self::PortalUsed),
            4 => Some(Self::MobKilled),
            5 => Some(Self::CauldronUsed),
            6 => Some(Self::PlayerDied),
            7 => Some(Self::BossKilled),
            8 => Some(Self::AgentCommand),
            9 => Some(Self::AgentCreated),
            10 => Some(Self::PatternRemoved),
            11 => Some(Self::SlashCommandExecuted),
            12 => Some(Self::FishBucketed),
            13 => Some(Self::MobBorn),
            14 => Some(Self::PetDied),
            15 => Some(Self::CauldronInteract),
            16 => Some(Self::ComposterInteract),
            17 => Some(Self::BellUsed),
            18 => Some(Self::EntityDefinitionTrigger),
            19 => Some(Self::RaidUpdate),
            20 => Some(Self::MovementAnomaly),
            21 => Some(Self::MovementCorrected),
            22 => Some(Self::ExtractHoney),
            23 => Some(Self::TargetBlockHit),
            24 => Some(Self::PiglinBarter),
            25 => Some(Self::CopperWaxedOrUnwaxed),
            26 => Some(Self::CodeBuilderAction),
            27 => Some(Self::CodeBuilderScoreboard),
            28 => Some(Self::StriderRiddenInLavaInOverworld),
            29 => Some(Self::SneakCloseToSculkSensor),
            30 => Some(Self::CarefulRestoration),
            31 => Some(Self::ItemUsedEvent),
            _ => None,
        }
    }

    pub fn ordinal(&self) -> i32 {
        *self as i32
    }
}

/// Event data variants
///
/// Matches Java: org/cloudburstmc/protocol/bedrock/data/event/EventData.java and subclasses
#[derive(Debug, Clone)]
pub enum EventData {
    /// Achievement was awarded
    AchievementAwarded {
        achievement_id: i32,
    },
    /// Entity interaction
    /// Note: interacted_entity_id added in v671
    EntityInteract {
        /// Added in v671, -1 for older versions
        interacted_entity_id: i64,
        interaction_type: i32,
        legacy_entity_type_id: i32,
        variant: i32,
        palette_color: u8,
    },
    /// Portal was built
    PortalBuilt {
        dimension_id: i32,
    },
    /// Portal was used
    PortalUsed {
        from_dimension_id: i32,
        to_dimension_id: i32,
    },
    /// Mob was killed
    MobKilled {
        killer_unique_entity_id: i64,
        victim_unique_entity_id: i64,
        killer_entity_type: i32,
        entity_damage_cause: i32,
        villager_trade_tier: i32,
        villager_display_name: String,
    },
    /// Cauldron was used
    CauldronUsed {
        potion_id: i32,
        color: i32,
        fill_level: i32,
    },
    /// Player died
    PlayerDied {
        attacker_entity_id: i32,
        attacker_variant: i32,
        entity_damage_cause: i32,
        /// Added in v354
        in_raid: bool,
    },
    /// Boss was killed
    BossKilled {
        boss_unique_entity_id: i64,
        player_party_size: i32,
        entity_type: i32,
    },
    /// Agent command (Education Edition, deprecated)
    AgentCommand {
        agent_result: i32,
        value: i32,
        command: String,
        data_key: String,
        output: String,
    },
    /// Agent was created
    AgentCreated,
    /// Pattern was removed
    PatternRemoved {
        item_id: i32,
        aux_value: i32,
        patterns_size: i32,
        pattern_index: i32,
        pattern_color: i32,
    },
    /// Slash command was executed
    SlashCommandExecuted {
        command_name: String,
        success_count: i32,
        /// Stored as output_messages list, semicolon-joined for wire format
        output_messages: Vec<String>,
    },
    /// Fish was bucketed
    FishBucketed {
        pattern: i32,
        preset: i32,
        bucketed_entity_type: i32,
        release: bool,
    },
    /// Mob was born
    MobBorn {
        entity_type: i32,
        variant: i32,
        color: u8,
    },
    /// Pet died
    PetDied {
        killed_by_owner: bool,
        killer_unique_entity_id: i64,
        pet_unique_entity_id: i64,
        entity_damage_cause: i32,
        /// Added in v340
        pet_entity_type: i32,
    },
    /// Cauldron interact
    CauldronInteract {
        block_interaction_type: i32,
        item_id: i32,
    },
    /// Composter interact
    ComposterInteract {
        block_interaction_type: i32,
        item_id: i32,
    },
    /// Bell used
    BellUsed {
        item_id: i32,
    },
    /// Entity definition trigger
    EntityDefinitionTrigger {
        event_name: String,
    },
    /// Raid update
    RaidUpdate {
        current_raid_wave: i32,
        total_raid_waves: i32,
        won_raid: bool,
    },
    /// Movement anomaly
    MovementAnomaly {
        event_type: u8,
        cheating_score: f32,
        average_pos_delta: f32,
        total_pos_delta: f32,
        min_pos_delta: f32,
        max_pos_delta: f32,
    },
    /// Movement corrected
    MovementCorrected {
        pos_delta: f32,
        cheating_score: f32,
        score_threshold: f32,
        distance_threshold: f32,
        duration_threshold: i32,
    },
    /// Extract honey
    ExtractHoney,
    /// Target block hit
    TargetBlockHit {
        redstone_level: i32,
    },
    /// Piglin barter
    PiglinBarter {
        item_id: i32,
        was_targeting_bartering_player: bool,
    },
    /// Copper waxed or unwaxed
    CopperWaxedOrUnwaxed {
        player_waxed_or_unwaxed_copper_block: bool,
    },
    /// Code builder action
    CodeBuilderAction {
        action: String,
    },
    /// Code builder scoreboard
    CodeBuilderScoreboard {
        objective_name: String,
        score: i32,
    },
    /// Strider ridden in lava in overworld
    StriderRiddenInLavaInOverworld,
    /// Sneak close to sculk sensor
    SneakCloseToSculkSensor,
    /// Careful restoration (@since v589)
    CarefulRestoration {
        items_crafted: i32,
    },
    /// Item used event (@since v685)
    /// Note: Uses little-endian fixed-size integers
    ItemUsedEvent {
        item_id: i16,
        item_aux: i32,
        use_method: i32,
        use_count: i32,
    },
    /// Unknown event type (for forward compatibility)
    Unknown {
        event_type: i32,
        raw_data: Vec<u8>,
    },
}

impl EventData {
    pub fn event_type(&self) -> EventDataType {
        match self {
            Self::AchievementAwarded { .. } => EventDataType::AchievementAwarded,
            Self::EntityInteract { .. } => EventDataType::EntityInteract,
            Self::PortalBuilt { .. } => EventDataType::PortalBuilt,
            Self::PortalUsed { .. } => EventDataType::PortalUsed,
            Self::MobKilled { .. } => EventDataType::MobKilled,
            Self::CauldronUsed { .. } => EventDataType::CauldronUsed,
            Self::PlayerDied { .. } => EventDataType::PlayerDied,
            Self::BossKilled { .. } => EventDataType::BossKilled,
            Self::AgentCommand { .. } => EventDataType::AgentCommand,
            Self::AgentCreated => EventDataType::AgentCreated,
            Self::PatternRemoved { .. } => EventDataType::PatternRemoved,
            Self::SlashCommandExecuted { .. } => EventDataType::SlashCommandExecuted,
            Self::FishBucketed { .. } => EventDataType::FishBucketed,
            Self::MobBorn { .. } => EventDataType::MobBorn,
            Self::PetDied { .. } => EventDataType::PetDied,
            Self::CauldronInteract { .. } => EventDataType::CauldronInteract,
            Self::ComposterInteract { .. } => EventDataType::ComposterInteract,
            Self::BellUsed { .. } => EventDataType::BellUsed,
            Self::EntityDefinitionTrigger { .. } => EventDataType::EntityDefinitionTrigger,
            Self::RaidUpdate { .. } => EventDataType::RaidUpdate,
            Self::MovementAnomaly { .. } => EventDataType::MovementAnomaly,
            Self::MovementCorrected { .. } => EventDataType::MovementCorrected,
            Self::ExtractHoney => EventDataType::ExtractHoney,
            Self::TargetBlockHit { .. } => EventDataType::TargetBlockHit,
            Self::PiglinBarter { .. } => EventDataType::PiglinBarter,
            Self::CopperWaxedOrUnwaxed { .. } => EventDataType::CopperWaxedOrUnwaxed,
            Self::CodeBuilderAction { .. } => EventDataType::CodeBuilderAction,
            Self::CodeBuilderScoreboard { .. } => EventDataType::CodeBuilderScoreboard,
            Self::StriderRiddenInLavaInOverworld => EventDataType::StriderRiddenInLavaInOverworld,
            Self::SneakCloseToSculkSensor => EventDataType::SneakCloseToSculkSensor,
            Self::CarefulRestoration { .. } => EventDataType::CarefulRestoration,
            Self::ItemUsedEvent { .. } => EventDataType::ItemUsedEvent,
            Self::Unknown { event_type, .. } => EventDataType::from_ordinal(*event_type)
                .unwrap_or(EventDataType::AchievementAwarded),
        }
    }
}

/// Packet ID: 65
///
/// Sent to notify the client about various game events.
///
/// ## Version History
/// - v291: Initial with core event types
/// - v332+: Additional event types added over time
/// - v898+: Event type ordinal written twice (signed then unsigned)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/EventPacket.java
#[derive(Debug, Clone)]
pub struct EventPacket {
    /// Unique entity ID associated with the event
    pub unique_entity_id: i64,
    /// Whether to use player ID
    pub use_player_id: bool,
    /// Event data
    pub event_data: EventData,
}

impl Default for EventPacket {
    fn default() -> Self {
        Self {
            unique_entity_id: 0,
            use_player_id: false,
            event_data: EventData::AgentCreated,
        }
    }
}

impl EventPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 65;

    /// Create a new EventPacket
    pub fn new(unique_entity_id: i64, event_data: EventData) -> Self {
        Self {
            unique_entity_id,
            use_player_id: false,
            event_data,
        }
    }
}

impl BedrockPacket for EventPacket {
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

impl VersionedPacket for EventPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_var_long(self.unique_entity_id);
        let event_type_ordinal = self.event_data.event_type().ordinal();
        buf.write_var_int(event_type_ordinal);
        buf.write_bool(self.use_player_id);

        // v898+: Write event type ordinal again as unsigned VarInt
        if version >= 898 {
            buf.write_unsigned_var_int(event_type_ordinal as u32);
        }

        self.serialize_event_data(buf, version)?;
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let unique_entity_id = buf.read_var_long()?;
        let event_type_ordinal = buf.read_var_int()?;
        let use_player_id = buf.read_bool()?;

        // v898+: Read and discard the duplicate event type ordinal
        if version >= 898 {
            let _ = buf.read_unsigned_var_int()?;
        }

        let event_data = Self::deserialize_event_data(buf, version, event_type_ordinal)?;

        Ok(Self {
            unique_entity_id,
            use_player_id,
            event_data,
        })
    }
}

impl EventPacket {
    /// Serialize event-specific data
    fn serialize_event_data(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        match &self.event_data {
            EventData::AchievementAwarded { achievement_id } => {
                buf.write_var_int(*achievement_id);
            }
            EventData::EntityInteract { interacted_entity_id, interaction_type, legacy_entity_type_id, variant, palette_color } => {
                // v671+: Write interacted_entity_id first
                if version >= 671 {
                    buf.write_var_long(*interacted_entity_id);
                }
                buf.write_var_int(*interaction_type);
                buf.write_var_int(*legacy_entity_type_id);
                buf.write_var_int(*variant);
                buf.put_u8(*palette_color);
            }
            EventData::PortalBuilt { dimension_id } => {
                buf.write_var_int(*dimension_id);
            }
            EventData::PortalUsed { from_dimension_id, to_dimension_id } => {
                buf.write_var_int(*from_dimension_id);
                buf.write_var_int(*to_dimension_id);
            }
            EventData::MobKilled { killer_unique_entity_id, victim_unique_entity_id, killer_entity_type, entity_damage_cause, villager_trade_tier, villager_display_name } => {
                buf.write_var_long(*killer_unique_entity_id);
                buf.write_var_long(*victim_unique_entity_id);
                buf.write_var_int(*killer_entity_type);
                buf.write_var_int(*entity_damage_cause);
                buf.write_var_int(*villager_trade_tier);
                buf.write_string(villager_display_name);
            }
            EventData::CauldronUsed { potion_id, color, fill_level } => {
                buf.write_unsigned_var_int(*potion_id as u32);
                buf.write_var_int(*color);
                buf.write_var_int(*fill_level);
            }
            EventData::PlayerDied { attacker_entity_id, attacker_variant, entity_damage_cause, in_raid } => {
                buf.write_var_int(*attacker_entity_id);
                buf.write_var_int(*attacker_variant);
                buf.write_var_int(*entity_damage_cause);
                if version >= 354 {
                    buf.write_bool(*in_raid);
                }
            }
            EventData::BossKilled { boss_unique_entity_id, player_party_size, entity_type } => {
                buf.write_var_long(*boss_unique_entity_id);
                buf.write_var_int(*player_party_size);
                buf.write_var_int(*entity_type);
            }
            EventData::AgentCommand { agent_result, value, command, data_key, output } => {
                buf.write_var_int(*agent_result);
                buf.write_var_int(*value);
                buf.write_string(command);
                buf.write_string(data_key);
                buf.write_string(output);
            }
            EventData::AgentCreated => {
                // No data
            }
            EventData::PatternRemoved { item_id, aux_value, patterns_size, pattern_index, pattern_color } => {
                buf.write_var_int(*item_id);
                buf.write_var_int(*aux_value);
                buf.write_var_int(*patterns_size);
                buf.write_var_int(*pattern_index);
                buf.write_var_int(*pattern_color);
            }
            EventData::SlashCommandExecuted { command_name, success_count, output_messages } => {
                buf.write_var_int(*success_count);
                buf.write_var_int(output_messages.len() as i32);
                buf.write_string(command_name);
                buf.write_string(&output_messages.join(";"));
            }
            EventData::FishBucketed { pattern, preset, bucketed_entity_type, release } => {
                buf.write_var_int(*pattern);
                buf.write_var_int(*preset);
                buf.write_var_int(*bucketed_entity_type);
                buf.write_bool(*release);
            }
            EventData::MobBorn { entity_type, variant, color } => {
                buf.write_var_int(*entity_type);
                buf.write_var_int(*variant);
                buf.put_u8(*color);
            }
            EventData::PetDied { killed_by_owner, killer_unique_entity_id, pet_unique_entity_id, entity_damage_cause, pet_entity_type } => {
                buf.write_bool(*killed_by_owner);
                buf.write_var_long(*killer_unique_entity_id);
                buf.write_var_long(*pet_unique_entity_id);
                buf.write_var_int(*entity_damage_cause);
                if version >= 340 {
                    buf.write_var_int(*pet_entity_type);
                }
            }
            EventData::CauldronInteract { block_interaction_type, item_id } => {
                buf.write_var_int(*block_interaction_type);
                buf.write_var_int(*item_id);
            }
            EventData::ComposterInteract { block_interaction_type, item_id } => {
                buf.write_var_int(*block_interaction_type);
                buf.write_var_int(*item_id);
            }
            EventData::BellUsed { item_id } => {
                buf.write_var_int(*item_id);
            }
            EventData::EntityDefinitionTrigger { event_name } => {
                buf.write_string(event_name);
            }
            EventData::RaidUpdate { current_raid_wave, total_raid_waves, won_raid } => {
                buf.write_var_int(*current_raid_wave);
                buf.write_var_int(*total_raid_waves);
                buf.write_bool(*won_raid);
            }
            EventData::MovementAnomaly { event_type, cheating_score, average_pos_delta, total_pos_delta, min_pos_delta, max_pos_delta } => {
                buf.put_u8(*event_type);
                buf.put_f32_le(*cheating_score);
                buf.put_f32_le(*average_pos_delta);
                buf.put_f32_le(*total_pos_delta);
                buf.put_f32_le(*min_pos_delta);
                buf.put_f32_le(*max_pos_delta);
            }
            EventData::MovementCorrected { pos_delta, cheating_score, score_threshold, distance_threshold, duration_threshold } => {
                buf.put_f32_le(*pos_delta);
                buf.put_f32_le(*cheating_score);
                buf.put_f32_le(*score_threshold);
                buf.put_f32_le(*distance_threshold);
                buf.write_var_int(*duration_threshold);
            }
            EventData::ExtractHoney => {
                // No data
            }
            EventData::TargetBlockHit { redstone_level } => {
                buf.write_var_int(*redstone_level);
            }
            EventData::PiglinBarter { item_id, was_targeting_bartering_player } => {
                buf.write_var_int(*item_id);
                buf.write_bool(*was_targeting_bartering_player);
            }
            EventData::CopperWaxedOrUnwaxed { player_waxed_or_unwaxed_copper_block } => {
                buf.write_bool(*player_waxed_or_unwaxed_copper_block);
            }
            EventData::CodeBuilderAction { action } => {
                buf.write_string(action);
            }
            EventData::CodeBuilderScoreboard { objective_name, score } => {
                buf.write_string(objective_name);
                buf.write_var_int(*score);
            }
            EventData::StriderRiddenInLavaInOverworld => {
                // No data
            }
            EventData::SneakCloseToSculkSensor => {
                // No data
            }
            EventData::CarefulRestoration { items_crafted } => {
                buf.write_var_int(*items_crafted);
            }
            EventData::ItemUsedEvent { item_id, item_aux, use_method, use_count } => {
                // v685+: Uses little-endian fixed-size integers
                buf.put_i16_le(*item_id);
                buf.put_i32_le(*item_aux);
                buf.put_i32_le(*use_method);
                buf.put_i32_le(*use_count);
            }
            EventData::Unknown { raw_data, .. } => {
                buf.extend_from_slice(raw_data);
            }
        }
        Ok(())
    }

    /// Deserialize event-specific data
    fn deserialize_event_data(buf: &mut Bytes, version: i32, event_type_ordinal: i32) -> Result<EventData, ProtocolError> {
        let event_data = match EventDataType::from_ordinal(event_type_ordinal) {
            Some(EventDataType::AchievementAwarded) => {
                EventData::AchievementAwarded {
                    achievement_id: buf.read_var_int()?,
                }
            }
            Some(EventDataType::EntityInteract) => {
                // v671+: interacted_entity_id is first
                let interacted_entity_id = if version >= 671 {
                    buf.read_var_long()?
                } else {
                    -1
                };
                EventData::EntityInteract {
                    interacted_entity_id,
                    interaction_type: buf.read_var_int()?,
                    legacy_entity_type_id: buf.read_var_int()?,
                    variant: buf.read_var_int()?,
                    palette_color: buf.get_u8(),
                }
            }
            Some(EventDataType::PortalBuilt) => {
                EventData::PortalBuilt {
                    dimension_id: buf.read_var_int()?,
                }
            }
            Some(EventDataType::PortalUsed) => {
                EventData::PortalUsed {
                    from_dimension_id: buf.read_var_int()?,
                    to_dimension_id: buf.read_var_int()?,
                }
            }
            Some(EventDataType::MobKilled) => {
                EventData::MobKilled {
                    killer_unique_entity_id: buf.read_var_long()?,
                    victim_unique_entity_id: buf.read_var_long()?,
                    killer_entity_type: buf.read_var_int()?,
                    entity_damage_cause: buf.read_var_int()?,
                    villager_trade_tier: buf.read_var_int()?,
                    villager_display_name: buf.read_string()?,
                }
            }
            Some(EventDataType::CauldronUsed) => {
                EventData::CauldronUsed {
                    potion_id: buf.read_var_int()?,
                    color: buf.read_var_int()?,
                    fill_level: buf.read_var_int()?,
                }
            }
            Some(EventDataType::PlayerDied) => {
                EventData::PlayerDied {
                    attacker_entity_id: buf.read_var_int()?,
                    attacker_variant: buf.read_var_int()?,
                    entity_damage_cause: buf.read_var_int()?,
                    in_raid: if version >= 354 { buf.read_bool()? } else { false },
                }
            }
            Some(EventDataType::BossKilled) => {
                EventData::BossKilled {
                    boss_unique_entity_id: buf.read_var_long()?,
                    player_party_size: buf.read_var_int()?,
                    entity_type: buf.read_var_int()?,
                }
            }
            Some(EventDataType::AgentCommand) => {
                EventData::AgentCommand {
                    agent_result: buf.read_var_int()?,
                    value: buf.read_var_int()?,
                    command: buf.read_string()?,
                    data_key: buf.read_string()?,
                    output: buf.read_string()?,
                }
            }
            Some(EventDataType::AgentCreated) => {
                EventData::AgentCreated
            }
            Some(EventDataType::PatternRemoved) => {
                EventData::PatternRemoved {
                    item_id: buf.read_var_int()?,
                    aux_value: buf.read_var_int()?,
                    patterns_size: buf.read_var_int()?,
                    pattern_index: buf.read_var_int()?,
                    pattern_color: buf.read_var_int()?,
                }
            }
            Some(EventDataType::SlashCommandExecuted) => {
                let success_count = buf.read_var_int()?;
                let _message_count = buf.read_var_int()?; // Read but not used - list parsed from joined string
                let command_name = buf.read_string()?;
                let output_string = buf.read_string()?;
                let output_messages: Vec<String> = output_string
                    .split(';')
                    .map(|s| s.to_string())
                    .collect();
                EventData::SlashCommandExecuted {
                    command_name,
                    success_count,
                    output_messages,
                }
            }
            Some(EventDataType::FishBucketed) => {
                EventData::FishBucketed {
                    pattern: buf.read_var_int()?,
                    preset: buf.read_var_int()?,
                    bucketed_entity_type: buf.read_var_int()?,
                    release: buf.read_bool()?,
                }
            }
            Some(EventDataType::MobBorn) => {
                EventData::MobBorn {
                    entity_type: buf.read_var_int()?,
                    variant: buf.read_var_int()?,
                    color: buf.get_u8(),
                }
            }
            Some(EventDataType::PetDied) => {
                EventData::PetDied {
                    killed_by_owner: buf.read_bool()?,
                    killer_unique_entity_id: buf.read_var_long()?,
                    pet_unique_entity_id: buf.read_var_long()?,
                    entity_damage_cause: buf.read_var_int()?,
                    pet_entity_type: if version >= 340 { buf.read_var_int()? } else { 0 },
                }
            }
            Some(EventDataType::CauldronInteract) => {
                EventData::CauldronInteract {
                    block_interaction_type: buf.read_var_int()?,
                    item_id: buf.read_var_int()?,
                }
            }
            Some(EventDataType::ComposterInteract) => {
                EventData::ComposterInteract {
                    block_interaction_type: buf.read_var_int()?,
                    item_id: buf.read_var_int()?,
                }
            }
            Some(EventDataType::BellUsed) => {
                EventData::BellUsed {
                    item_id: buf.read_var_int()?,
                }
            }
            Some(EventDataType::EntityDefinitionTrigger) => {
                EventData::EntityDefinitionTrigger {
                    event_name: buf.read_string()?,
                }
            }
            Some(EventDataType::RaidUpdate) => {
                EventData::RaidUpdate {
                    current_raid_wave: buf.read_var_int()?,
                    total_raid_waves: buf.read_var_int()?,
                    won_raid: buf.read_bool()?,
                }
            }
            Some(EventDataType::MovementAnomaly) => {
                EventData::MovementAnomaly {
                    event_type: buf.get_u8(),
                    cheating_score: buf.get_f32_le(),
                    average_pos_delta: buf.get_f32_le(),
                    total_pos_delta: buf.get_f32_le(),
                    min_pos_delta: buf.get_f32_le(),
                    max_pos_delta: buf.get_f32_le(),
                }
            }
            Some(EventDataType::MovementCorrected) => {
                EventData::MovementCorrected {
                    pos_delta: buf.get_f32_le(),
                    cheating_score: buf.get_f32_le(),
                    score_threshold: buf.get_f32_le(),
                    distance_threshold: buf.get_f32_le(),
                    duration_threshold: buf.read_var_int()?,
                }
            }
            Some(EventDataType::ExtractHoney) => {
                EventData::ExtractHoney
            }
            Some(EventDataType::TargetBlockHit) => {
                EventData::TargetBlockHit {
                    redstone_level: buf.read_var_int()?,
                }
            }
            Some(EventDataType::PiglinBarter) => {
                EventData::PiglinBarter {
                    item_id: buf.read_var_int()?,
                    was_targeting_bartering_player: buf.read_bool()?,
                }
            }
            Some(EventDataType::CopperWaxedOrUnwaxed) => {
                EventData::CopperWaxedOrUnwaxed {
                    player_waxed_or_unwaxed_copper_block: buf.read_bool()?,
                }
            }
            Some(EventDataType::CodeBuilderAction) => {
                EventData::CodeBuilderAction {
                    action: buf.read_string()?,
                }
            }
            Some(EventDataType::CodeBuilderScoreboard) => {
                EventData::CodeBuilderScoreboard {
                    objective_name: buf.read_string()?,
                    score: buf.read_var_int()?,
                }
            }
            Some(EventDataType::StriderRiddenInLavaInOverworld) => {
                EventData::StriderRiddenInLavaInOverworld
            }
            Some(EventDataType::SneakCloseToSculkSensor) => {
                EventData::SneakCloseToSculkSensor
            }
            Some(EventDataType::CarefulRestoration) => {
                EventData::CarefulRestoration {
                    items_crafted: buf.read_var_int()?,
                }
            }
            Some(EventDataType::ItemUsedEvent) => {
                // v685+: Uses little-endian fixed-size integers
                EventData::ItemUsedEvent {
                    item_id: buf.get_i16_le(),
                    item_aux: buf.get_i32_le(),
                    use_method: buf.get_i32_le(),
                    use_count: buf.get_i32_le(),
                }
            }
            None => {
                // Unknown event type - store remaining bytes
                let remaining = buf.remaining();
                let mut raw_data = vec![0u8; remaining];
                buf.copy_to_slice(&mut raw_data);
                EventData::Unknown {
                    event_type: event_type_ordinal,
                    raw_data,
                }
            }
        };
        Ok(event_data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_achievement_awarded() {
        let packet = EventPacket::new(12345, EventData::AchievementAwarded { achievement_id: 5 });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.unique_entity_id, 12345);
        match decoded.event_data {
            EventData::AchievementAwarded { achievement_id } => {
                assert_eq!(achievement_id, 5);
            }
            _ => panic!("Wrong event type"),
        }
    }

    #[test]
    fn test_roundtrip_portal_used() {
        let packet = EventPacket::new(1, EventData::PortalUsed {
            from_dimension_id: 0,
            to_dimension_id: 1,
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EventPacket::deserialize(&mut read_buf, 291).unwrap();

        match decoded.event_data {
            EventData::PortalUsed { from_dimension_id, to_dimension_id } => {
                assert_eq!(from_dimension_id, 0);
                assert_eq!(to_dimension_id, 1);
            }
            _ => panic!("Wrong event type"),
        }
    }

    #[test]
    fn test_roundtrip_agent_created() {
        let packet = EventPacket::new(999, EventData::AgentCreated);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(matches!(decoded.event_data, EventData::AgentCreated));
    }

    #[test]
    fn test_roundtrip_player_died_v354() {
        let packet = EventPacket::new(100, EventData::PlayerDied {
            attacker_entity_id: 50,
            attacker_variant: 1,
            entity_damage_cause: 3,
            in_raid: true,
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 354).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EventPacket::deserialize(&mut read_buf, 354).unwrap();

        match decoded.event_data {
            EventData::PlayerDied { in_raid, .. } => {
                assert!(in_raid);
            }
            _ => panic!("Wrong event type"),
        }
    }

    #[test]
    fn test_roundtrip_entity_interact_v671() {
        let packet = EventPacket::new(100, EventData::EntityInteract {
            interacted_entity_id: 42,
            interaction_type: 1,
            legacy_entity_type_id: 2,
            variant: 3,
            palette_color: 4,
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 671).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EventPacket::deserialize(&mut read_buf, 671).unwrap();

        match decoded.event_data {
            EventData::EntityInteract { interacted_entity_id, interaction_type, legacy_entity_type_id, variant, palette_color } => {
                assert_eq!(interacted_entity_id, 42);
                assert_eq!(interaction_type, 1);
                assert_eq!(legacy_entity_type_id, 2);
                assert_eq!(variant, 3);
                assert_eq!(palette_color, 4);
            }
            _ => panic!("Wrong event type"),
        }
    }

    #[test]
    fn test_roundtrip_item_used_event_v685() {
        let packet = EventPacket::new(100, EventData::ItemUsedEvent {
            item_id: 123,
            item_aux: 456,
            use_method: 1,
            use_count: 5,
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 685).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EventPacket::deserialize(&mut read_buf, 685).unwrap();

        match decoded.event_data {
            EventData::ItemUsedEvent { item_id, item_aux, use_method, use_count } => {
                assert_eq!(item_id, 123);
                assert_eq!(item_aux, 456);
                assert_eq!(use_method, 1);
                assert_eq!(use_count, 5);
            }
            _ => panic!("Wrong event type"),
        }
    }

    #[test]
    fn test_roundtrip_v898_format() {
        // v898 writes event type ordinal twice
        let packet = EventPacket::new(100, EventData::AchievementAwarded { achievement_id: 10 });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EventPacket::deserialize(&mut read_buf, 898).unwrap();

        match decoded.event_data {
            EventData::AchievementAwarded { achievement_id } => {
                assert_eq!(achievement_id, 10);
            }
            _ => panic!("Wrong event type"),
        }
    }

    #[test]
    fn test_event_data_type_roundtrip() {
        for ordinal in 0..=31i32 {
            if let Some(event_type) = EventDataType::from_ordinal(ordinal) {
                assert_eq!(event_type.ordinal(), ordinal);
            }
        }
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(EventPacket::PACKET_ID, 65);
        assert_eq!(EventPacket::packet_id(), 65);
    }

    #[test]
    fn test_slash_command_executed_roundtrip() {
        let packet = EventPacket::new(100, EventData::SlashCommandExecuted {
            command_name: "test".to_string(),
            success_count: 1,
            output_messages: vec!["msg1".to_string(), "msg2".to_string()],
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EventPacket::deserialize(&mut read_buf, 291).unwrap();

        match decoded.event_data {
            EventData::SlashCommandExecuted { command_name, success_count, output_messages } => {
                assert_eq!(command_name, "test");
                assert_eq!(success_count, 1);
                assert_eq!(output_messages, vec!["msg1".to_string(), "msg2".to_string()]);
            }
            _ => panic!("Wrong event type"),
        }
    }
}
