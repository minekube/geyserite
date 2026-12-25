//! Ported from: org/geysermc/geyser/entity/type/living/animal/TurtleEntity.java

use super::super::super::{Cx, EntityClass};
use super::AnimalEntity;
use crate::entity::EntityFlag;
use crate::entity::class::FoodTag;
use crate::session::cache::tags::ItemTag;

#[derive(Default)]
pub struct TurtleEntity {
    parent: AnimalEntity,
}

impl EntityClass for TurtleEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::TURTLE_FOOD)
    }

    fn adult_size(&self, _cx: Cx) -> f32 {
        0.7
    }

    fn baby_size(&self, _cx: Cx) -> f32 {
        0.15
    }

    /// On Java nobody can put a lead on it
    fn can_be_leashed(&self, _cx: Cx) -> bool {
        false
    }
}

impl TurtleEntity {
    pub fn set_pregnant(&self, cx: Cx, is_pregnant: bool) {
        cx.set_flag(EntityFlag::IsPregnant, is_pregnant);
    }

    pub fn set_laying_egg(&self, cx: Cx, is_laying: bool) {
        cx.set_flag(EntityFlag::LayingEgg, is_laying);
    }
}
