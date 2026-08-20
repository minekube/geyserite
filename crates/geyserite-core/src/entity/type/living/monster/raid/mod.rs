//! Raid participant entity types
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/raid/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/raid

pub mod abstract_illager_entity;
pub mod raid_participant_entity;

pub use abstract_illager_entity::AbstractIllagerEntity;
pub use raid_participant_entity::RaidParticipantEntity;
