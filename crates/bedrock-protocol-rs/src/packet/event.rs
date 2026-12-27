//! Something the client counts in its telemetry
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EventPacket.java

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::prelude::*;

wire_enum! {
    pub enum BlockInteractionType {
        None = 0,
        Extend = 1,
        Clone = 2,
        Lock = 3,
        Create = 4,
        CreateLocator = 5,
        Rename = 6,
        ItemPlaced = 7,
        ItemRemoved = 8,
        Cooking = 9,
        Dousing = 10,
        Lighting = 11,
        Haystack = 12,
        Filled = 13,
        Emptied = 14,
        AddDye = 15,
        DyeItem = 16,
        ClearItem = 17,
        EnchantArrow = 18,
        CompostItemPlace = 19,
        RecoveredBonemeal = 20,
        BookPlaced = 21,
        BookOpen = 22,
        Disenchant = 23,
        Repair = 24,
        DisenchantAndRepair = 25,
    }
}

/// The ids are those of `getPayloadType`. Events without one can't be sent since version 898.
#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum EventData {
    #[id(0)]
    AchievementAwarded { achievement_id: u8 },
    #[id(1)]
    EntityInteract {
        #[wire(VarLong)]
        interacted_entity_id: i64,
        interaction_type: u8,
        legacy_entity_type_id: i32,
        variant: i32,
        palette_color: u8,
    },
    #[id(2)]
    PortalBuilt { dimension_id: i32 },
    #[id(3)]
    PortalUsed { from_dimension_id: i32, to_dimension_id: i32 },
    #[id(4)]
    MobKilled {
        #[wire(VarLong)]
        killer_unique_entity_id: i64,
        #[wire(VarLong)]
        victim_unique_entity_id: i64,
        killer_entity_type: i32,
        entity_damage_cause: i32,
        villager_trade_tier: i32,
        villager_display_name: String,
    },
    #[id(5)]
    CauldronUsed {
        #[wire(VarUint)]
        color: u32,
        potion_id: i16,
        fill_level: i16,
    },
    #[id(6)]
    PlayerDied { attacker_entity_id: i32, attacker_variant: i32, entity_damage_cause: i32, in_raid: bool },
    #[id(7)]
    BossKilled {
        #[wire(VarLong)]
        boss_unique_entity_id: i64,
        player_party_size: i32,
        boss_entity_type: i32,
    },
    #[id(8)]
    SlashCommandExecuted {
        success_count: i32,
        error_count: i32,
        command_name: String,
        /// Joined with ";"
        #[wire(MaxString<2048>)]
        output_messages: String,
    },
    #[id(9)]
    MobBorn { entity_type: i32, variant: i32, color: u8 },
    #[id(10)]
    CauldronInteract {
        #[wire(U8)]
        block_interaction_type: BlockInteractionType,
        item_id: i16,
    },
    #[id(11)]
    ComposterInteract {
        #[wire(U8)]
        block_interaction_type: BlockInteractionType,
        item_id: i16,
    },
    #[id(12)]
    BellUsed { item_id: i16 },
    #[id(13)]
    EntityDefinitionTrigger { event_name: String },
    #[id(14)]
    RaidUpdate { current_wave: i32, total_waves: i32, winner: bool },
    #[id(15)]
    TargetBlockHit { redstone_level: i32 },
    #[id(16)]
    PiglinBarter { item_runtime_id: i32, targeting_player: bool },
    #[id(17)]
    CopperWaxedOrUnwaxed { block_runtime_id: i32 },
    #[id(18)]
    CodeBuilderAction { action: String },
    #[id(19)]
    CodeBuilderScoreboard { objective_name: String, score: i32 },
    #[id(20)]
    ItemUsed {
        item_id: i16,
        #[wire(I32Le)]
        item_aux: i32,
        #[wire(I32Le)]
        use_method: i32,
        #[wire(I32Le)]
        use_count: i32,
    },
}

/// The ordinals of `EventDataType` for the payload types from 0 on
const EVENT_TYPES: [i32; 21] = [0, 1, 2, 3, 4, 5, 6, 7, 11, 13, 15, 16, 17, 18, 19, 23, 24, 25, 26, 27, 31];

#[derive(Debug, Clone, PartialEq)]
pub struct EventPacket {
    pub unique_entity_id: i64,
    pub use_player_id: bool,
    pub event_data: EventData,
}

impl VersionedPacket for EventPacket {
    fn packet_id() -> u32 {
        65
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let mut data = BytesMut::new();
        self.event_data.write(&mut data, version)?;
        buf.write_var_long(self.unique_entity_id);
        // The payload type is the first byte of the data
        buf.write_var_int(EVENT_TYPES[data[0] as usize]);
        buf.write_bool(self.use_player_id);
        buf.extend_from_slice(&data);
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let unique_entity_id = buf.read_var_long()?;
        let event_type = buf.read_var_int()?;
        let use_player_id = buf.read_bool()?;
        let expected = EVENT_TYPES.iter().position(|known| *known == event_type);
        if expected.is_none() || expected != buf.first().map(|payload| *payload as usize) {
            return Err(ProtocolError::InvalidEnumValue(event_type));
        }
        Ok(Self { unique_entity_id, use_player_id, event_data: Wire::read(buf, version)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(event_data: EventData, expected: &[u8]) {
        let packet = EventPacket { unique_entity_id: 1, use_player_id: true, event_data };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(&buf[..], expected);
        assert_eq!(EventPacket::deserialize(&mut buf.freeze(), 2169).unwrap(), packet);
    }

    #[test]
    fn the_payload_type_is_not_the_event_type() {
        check(EventData::MobBorn { entity_type: 1, variant: 2, color: 3 }, &[2, 26, 1, 9, 2, 4, 3]);
        check(
            EventData::ItemUsed { item_id: 1, item_aux: 2, use_method: 3, use_count: 4 },
            &[2, 62, 1, 20, 1, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0],
        );
        check(EventData::CauldronUsed { color: 5, potion_id: 6, fill_level: -1 }, &[2, 10, 1, 5, 5, 6, 0, 0xff, 0xff]);
    }

    #[test]
    fn a_payload_that_does_not_fit_is_an_error() {
        assert!(EventPacket::deserialize(&mut Bytes::from_static(&[2, 26, 1, 8, 2, 4, 3]), 2169).is_err());
        assert!(EventPacket::deserialize(&mut Bytes::from_static(&[2, 18, 1, 9]), 2169).is_err());
        assert!(EventPacket::deserialize(&mut Bytes::from_static(&[2, 26, 1]), 2169).is_err());
    }
}
