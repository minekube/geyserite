//! Event packet
//!
//! Sent to notify the client about various game events.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EventPacket.java
//!
//! Serializers: v291, v332, v340, v354, v471, v589, v898
//!
//! Packet ID: 65
//!
//! Tier 2 packet: Complex polymorphic EventData with many event types.
//!
//! Note: This is a simplified implementation with common event types.
//! Additional event types can be added as needed.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Event data types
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
    CauldronBlockUsed = 15,
    ComposterBlockUsed = 16,
    BellBlockUsed = 17,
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
            15 => Some(Self::CauldronBlockUsed),
            16 => Some(Self::ComposterBlockUsed),
            17 => Some(Self::BellBlockUsed),
            _ => None,
        }
    }

    pub fn ordinal(&self) -> i32 {
        *self as i32
    }
}

/// Event data variants
///
/// This is a simplified implementation with common event types.
#[derive(Debug, Clone)]
pub enum EventData {
    /// Achievement was awarded
    AchievementAwarded {
        achievement_id: i32,
    },
    /// Entity interaction
    EntityInteract {
        interaction_type: i32,
        entity_type: i32,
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
        error_count: i32,
        error_list: String,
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
        pet_entity_type: i32,
    },
    /// Cauldron block used (separate from CauldronUsed)
    CauldronBlockUsed {
        block_interaction_type: i32,
        item_id: i32,
    },
    /// Composter block used
    ComposterBlockUsed {
        block_interaction_type: i32,
        item_id: i32,
    },
    /// Bell block used
    BellBlockUsed {
        item_id: i32,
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
            Self::CauldronBlockUsed { .. } => EventDataType::CauldronBlockUsed,
            Self::ComposterBlockUsed { .. } => EventDataType::ComposterBlockUsed,
            Self::BellBlockUsed { .. } => EventDataType::BellBlockUsed,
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
        buf.write_var_int(self.event_data.event_type().ordinal());
        buf.write_bool(self.use_player_id);

        match &self.event_data {
            EventData::AchievementAwarded { achievement_id } => {
                buf.write_var_int(*achievement_id);
            }
            EventData::EntityInteract { interaction_type, entity_type, variant, palette_color } => {
                buf.write_var_int(*interaction_type);
                buf.write_var_int(*entity_type);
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
                buf.write_var_int(*potion_id);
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
            EventData::SlashCommandExecuted { command_name, success_count, error_count, error_list } => {
                buf.write_string(command_name);
                buf.write_var_int(*success_count);
                buf.write_var_int(*error_count);
                buf.write_string(error_list);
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
            EventData::CauldronBlockUsed { block_interaction_type, item_id } => {
                buf.write_var_int(*block_interaction_type);
                buf.write_var_int(*item_id);
            }
            EventData::ComposterBlockUsed { block_interaction_type, item_id } => {
                buf.write_var_int(*block_interaction_type);
                buf.write_var_int(*item_id);
            }
            EventData::BellBlockUsed { item_id } => {
                buf.write_var_int(*item_id);
            }
            EventData::Unknown { raw_data, .. } => {
                buf.extend_from_slice(raw_data);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let unique_entity_id = buf.read_var_long()?;
        let event_type_ordinal = buf.read_var_int()?;
        let use_player_id = buf.read_bool()?;

        let event_data = match EventDataType::from_ordinal(event_type_ordinal) {
            Some(EventDataType::AchievementAwarded) => {
                EventData::AchievementAwarded {
                    achievement_id: buf.read_var_int()?,
                }
            }
            Some(EventDataType::EntityInteract) => {
                EventData::EntityInteract {
                    interaction_type: buf.read_var_int()?,
                    entity_type: buf.read_var_int()?,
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
                EventData::SlashCommandExecuted {
                    command_name: buf.read_string()?,
                    success_count: buf.read_var_int()?,
                    error_count: buf.read_var_int()?,
                    error_list: buf.read_string()?,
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
            Some(EventDataType::CauldronBlockUsed) => {
                EventData::CauldronBlockUsed {
                    block_interaction_type: buf.read_var_int()?,
                    item_id: buf.read_var_int()?,
                }
            }
            Some(EventDataType::ComposterBlockUsed) => {
                EventData::ComposterBlockUsed {
                    block_interaction_type: buf.read_var_int()?,
                    item_id: buf.read_var_int()?,
                }
            }
            Some(EventDataType::BellBlockUsed) => {
                EventData::BellBlockUsed {
                    item_id: buf.read_var_int()?,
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

        Ok(Self {
            unique_entity_id,
            use_player_id,
            event_data,
        })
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
    fn test_event_data_type_roundtrip() {
        for ordinal in 0..=17i32 {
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
}
