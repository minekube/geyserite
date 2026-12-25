//! Ported from: org/geysermc/geyser/entity/type/living/monster/PhantomEntity.java

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;

#[derive(Default)]
pub struct PhantomEntity {
    parent: MonsterEntity,
}

impl EntityClass for PhantomEntity {
    inherit!();
}

impl PhantomEntity {
    pub fn set_phantom_scale(&self, cx: Cx, size: i32) {
        let (width, height) = (cx.definition().width, cx.definition().height);
        // The model and the box grow by different amounts, and Bedrock scales both
        let model_scale = 1.0 + 0.15 * size as f32;
        let box_scale = (1.0 + 0.2 * size as f32 / width) / model_scale;
        cx.set_dimensions(box_scale * width, box_scale * height);
        cx.set_scale(model_scale);
    }
}
