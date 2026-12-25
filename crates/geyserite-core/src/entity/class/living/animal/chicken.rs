//! Ported from: org/geysermc/geyser/entity/type/living/animal/farm/ChickenEntity.java

use super::super::super::{Cx, EntityClass};
use super::TemperatureVariantAnimal;
use crate::entity::class::FoodTag;
use crate::session::cache::tags::ItemTag;

#[derive(Default)]
pub struct ChickenEntity {
    parent: TemperatureVariantAnimal,
}

impl EntityClass for ChickenEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::CHICKEN_FOOD)
    }
}
