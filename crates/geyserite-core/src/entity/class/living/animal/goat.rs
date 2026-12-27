//! Ported from: org/geysermc/geyser/entity/type/living/animal/GoatEntity.java

use bedrock_protocol_rs::packet::sound_events;
use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass, Field};
use super::AnimalEntity;
use crate::entity::class::FoodTag;
use crate::entity::Pose;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::InteractionResult;

#[derive(Default)]
pub struct GoatEntity {
    parent: AnimalEntity,
    is_screamer: Field<bool>,
    has_left_horn: Field<bool>,
    has_right_horn: Field<bool>,
}

impl EntityClass for GoatEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::GOAT_FOOD)
    }

    fn set_dimensions_from_pose(&self, cx: Cx, pose: Pose) {
        if pose == Pose::LongJumping {
            cx.set_dimensions(0.9 * 0.7, 1.3 * 0.7);
        } else {
            self.parent.set_dimensions_from_pose(cx, pose);
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if !cx.can_be_milked(item) {
            return self.parent.mob_interact(cx, hand, item);
        }
        cx.play_sound_event(if self.is_screamer.get() { sound_events::MILK_SCREAMER } else { sound_events::MILK });
        InteractionResult::Success
    }
}

impl GoatEntity {
    pub fn set_screamer(&self, _cx: Cx, is_screamer: bool) {
        self.is_screamer.set(is_screamer);
    }

    pub fn set_has_left_horn(&self, cx: Cx, has_horn: bool) {
        self.has_left_horn.set(has_horn);
        self.update_horn_count(cx);
    }

    pub fn set_has_right_horn(&self, cx: Cx, has_horn: bool) {
        self.has_right_horn.set(has_horn);
        self.update_horn_count(cx);
    }

    fn update_horn_count(&self, cx: Cx) {
        let horns = i32::from(self.has_left_horn.get()) + i32::from(self.has_right_horn.get());
        cx.put_int(entity_data_id::GOAT_HORN_COUNT, horns);
    }
}
