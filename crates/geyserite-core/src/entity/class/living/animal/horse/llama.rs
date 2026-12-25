//! Ported from: org/geysermc/geyser/entity/type/living/animal/horse/LlamaEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/horse/TraderLlamaEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::super::{Cx, EntityClass, Field};
use super::ChestedHorseEntity;
use crate::entity::EquipmentSlot;
use crate::entity::class::FoodTag;
use crate::session::cache::tags::ItemTag;

pub struct LlamaEntity {
    parent: ChestedHorseEntity,
    strength: Field<i32>,
}

impl Default for LlamaEntity {
    fn default() -> Self {
        Self { parent: ChestedHorseEntity::default(), strength: Field::new(1) }
    }
}

impl EntityClass for LlamaEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // How many slots it has for each strength
        cx.put_int(entity_data_id::CONTAINER_STRENGTH_MODIFIER, 3);
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::LLAMA_FOOD)
    }

    fn can_use_slot(&self, _cx: Cx, _slot: EquipmentSlot) -> bool {
        true
    }
}

impl LlamaEntity {
    pub fn set_strength(&self, cx: Cx, strength: i32) {
        let strength = strength.clamp(1, 5);
        self.strength.set(strength);
        cx.put_int(entity_data_id::STRENGTH, strength);
    }

    /// How much it can carry
    pub fn strength(&self) -> i32 {
        self.strength.get()
    }
}

#[derive(Default)]
pub struct TraderLlamaEntity {
    parent: LlamaEntity,
}

impl EntityClass for TraderLlamaEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.put_int(entity_data_id::MARK_VARIANT, 1);
    }
}
