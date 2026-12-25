//! Ported from: org/geysermc/geyser/entity/type/living/animal/tameable/CatEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::super::{Cx, EntityClass, Field, Rotation};
use super::tameable_entity::sit_or_stand;
use super::TameableEntity;
use crate::entity::class::{variants, FoodTag};
use crate::entity::{EntityFlag, Vec3f};
use crate::inventory::GeyserItemStack;
use crate::registry::java::JavaRegistries;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

const RED_COLLAR: i8 = 14;

pub struct CatEntity {
    parent: TameableEntity,
    collar_color: Field<i8>,
}

impl Default for CatEntity {
    fn default() -> Self {
        Self { parent: TameableEntity::default(), collar_color: Field::new(RED_COLLAR) }
    }
}

impl EntityClass for CatEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.put_int(entity_data_id::VARIANT, variants::BLACK_CAT as i32);
    }

    fn update_rotation(&self, cx: Cx, yaw: f32, pitch: f32, on_ground: bool) {
        // Otherwise the head doesn't turn with the body
        let rotation = Rotation { yaw, pitch, head_yaw: yaw };
        cx.class().move_relative_raw(cx, Vec3f::zero(), rotation, on_ground);
    }

    fn adult_size(&self, _cx: Cx) -> f32 {
        0.8
    }

    fn baby_size(&self, _cx: Cx) -> f32 {
        0.4
    }

    fn set_tameable_flags(&self, cx: Cx, flags: i8) {
        self.parent.set_tameable_flags(cx, flags);
        self.update_collar_color(cx);
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::CAT_FOOD)
    }

    fn test_mob_interaction(&self, cx: Cx, _hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if self.obeys_player(cx) {
            sit_or_stand(cx)
        } else if self.can_be_fed(cx, item) {
            InteractiveTag::Feed
        } else {
            InteractiveTag::None
        }
    }

    fn mob_interact(&self, cx: Cx, _hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if self.obeys_player(cx) || self.can_be_fed(cx, item) {
            InteractionResult::Success
        } else {
            InteractionResult::Pass
        }
    }
}

impl CatEntity {
    pub fn set_variant(&self, cx: Cx, variant: i32) {
        if let Some(variant) = cx.variant(JavaRegistries::CAT_VARIANT, variant) {
            cx.put_int(entity_data_id::VARIANT, variant as i32);
        }
    }

    pub fn set_resting(&self, cx: Cx, resting: bool) {
        cx.set_flag(EntityFlag::Resting, resting);
    }

    pub fn set_collar_color(&self, cx: Cx, color: i32) {
        self.collar_color.set(color as i8);
        self.update_collar_color(cx);
    }

    fn update_collar_color(&self, cx: Cx) {
        // A wild cat would be red all over
        if cx.flag(EntityFlag::Tamed) {
            cx.put_byte(entity_data_id::COLOR, self.collar_color.get());
        }
    }

    fn obeys_player(&self, cx: Cx) -> bool {
        cx.flag(EntityFlag::Tamed) && self.parent.is_owned_by_player(cx)
    }

    fn can_be_fed(&self, cx: Cx, item: &GeyserItemStack) -> bool {
        let is_hurt = self.health(cx) < self.max_health(cx);
        cx.can_eat(item) && (is_hurt || !cx.flag(EntityFlag::Tamed))
    }
}
