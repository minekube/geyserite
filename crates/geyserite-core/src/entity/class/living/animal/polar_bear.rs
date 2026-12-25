//! Ported from: org/geysermc/geyser/entity/type/living/animal/PolarBearEntity.java

use super::super::super::EntityClass;
use super::AnimalEntity;

/// Players can't feed it.
#[derive(Default)]
pub struct PolarBearEntity {
    parent: AnimalEntity,
}

impl EntityClass for PolarBearEntity {
    inherit!();
}
