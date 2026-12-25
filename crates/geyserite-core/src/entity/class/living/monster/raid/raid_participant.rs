//! Ported from: org/geysermc/geyser/entity/type/living/monster/raid/RaidParticipantEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/monster/raid/AbstractIllagerEntity.java

use super::super::super::super::EntityClass;
use super::super::MonsterEntity;

#[derive(Default)]
pub struct RaidParticipantEntity {
    parent: MonsterEntity,
}

impl EntityClass for RaidParticipantEntity {
    inherit!();
}
