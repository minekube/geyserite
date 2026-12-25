//! Ported from: org/geysermc/geyser/entity/type/living/monster/cubemob/AbstractCubeEntity.java

use super::super::super::super::{Cx, EntityClass};
use super::super::super::AgeableEntity;

#[derive(Default)]
pub struct AbstractCubeEntity {
    parent: AgeableEntity,
}

impl EntityClass for AbstractCubeEntity {
    inherit!();

    fn set_cube_scale(&self, cx: Cx, size: i32) {
        cx.set_scale(0.1 + size as f32);
    }
}
