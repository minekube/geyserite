//! Ported from: org/geysermc/geyser/entity/type/living/monster/GiantEntity.java

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;

/// A large zombie on Bedrock
#[derive(Default)]
pub struct GiantEntity {
    parent: MonsterEntity,
}

impl EntityClass for GiantEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.set_scale(6.0);
    }
}
