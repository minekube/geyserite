//! Mobs that can be babies
//!
//! Ported from: org/geysermc/geyser/entity/type/living/AgeableEntity.java

use super::super::{Cx, EntityClass};
use super::MobEntity;
use crate::entity::EntityFlag;

#[derive(Default)]
pub struct AgeableEntity {
    parent: MobEntity,
}

impl EntityClass for AgeableEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // The size of the entity on Bedrock can differ from the one on Java
        cx.set_scale(cx.class().adult_size(cx));
    }

    fn set_baby(&self, cx: Cx, baby: bool) {
        let size = if baby { cx.class().baby_size(cx) } else { cx.class().adult_size(cx) };
        cx.set_scale(size);
        cx.set_flag(EntityFlag::Baby, baby);
        cx.set_dimensions(cx.definition().width * size, cx.definition().height * size);
    }
}
