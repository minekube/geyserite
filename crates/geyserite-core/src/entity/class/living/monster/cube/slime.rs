//! Ported from: org/geysermc/geyser/entity/type/living/monster/cubemob/SlimeEntity.java

use super::super::super::super::{Cx, EntityClass};
use super::AbstractCubeEntity;

#[derive(Default)]
pub struct SlimeEntity {
    parent: AbstractCubeEntity,
}

impl EntityClass for SlimeEntity {
    inherit!();

    fn is_enemy(&self, _cx: Cx) -> bool {
        true
    }

    /// The smallest ones are no babies in Java
    fn is_baby(&self, _cx: Cx) -> bool {
        false
    }
}
