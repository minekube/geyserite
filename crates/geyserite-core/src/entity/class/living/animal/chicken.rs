//! Ported from: org/geysermc/geyser/entity/type/living/animal/farm/ChickenEntity.java

use super::super::super::{Cx, EntityClass};
use super::TemperatureVariantAnimal;

#[derive(Default)]
pub struct ChickenEntity {
    parent: TemperatureVariantAnimal,
}

impl EntityClass for ChickenEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<&'static str> {
        Some("chicken_food")
    }
}
