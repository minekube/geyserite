//! Ported from: org/geysermc/geyser/entity/type/living/animal/horse/CamelEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/horse/CamelHuskEntity.java

use bedrock_protocol_rs::packet::ContainerType;
use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::super::{Cx, EntityClass};
use super::AbstractHorseEntity;
use crate::entity::class::FoodTag;
use crate::entity::vehicle::should_simulate;
use crate::entity::{EntityFlag, Pose};
use crate::session::cache::tags::ItemTag;

#[derive(Default)]
pub struct CamelEntity {
    parent: AbstractHorseEntity,
}

impl EntityClass for CamelEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.put_byte(entity_data_id::CONTAINER_TYPE, ContainerType::Horse as i8);
        // All of them are, without a flag on Java
        cx.set_flag(EntityFlag::Tamed, true);
    }

    fn set_horse_flags(&self, cx: Cx, flags: i8) {
        cx.set_eating_flags(flags);
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::CAMEL_FOOD)
    }

    fn set_pose(&self, cx: Cx, pose: Pose) {
        cx.set_flag(EntityFlag::Sitting, pose == Pose::Sitting);
        self.parent.set_pose(cx, pose);
    }

    fn set_dimensions_from_pose(&self, cx: Cx, pose: Pose) {
        if pose == Pose::Sitting {
            cx.set_dimensions(cx.definition().width, cx.definition().height - Self::SITTING_HEIGHT_DIFFERENCE);
        } else {
            self.parent.set_dimensions_from_pose(cx, pose);
        }
    }
}

impl CamelEntity {
    /// How much lower a camel is that sits
    pub const SITTING_HEIGHT_DIFFERENCE: f32 = 1.43;

    pub fn set_dashing(&self, cx: Cx, is_dashing: bool) {
        // Bedrock shows the animation while there is a cooldown and the camel is in the air. On
        // Java, only the start of a dash also starts the cooldown.
        if is_dashing {
            cx.set_flag(EntityFlag::HasDashCooldown, true);
            cx.session.change_vehicle(cx.entity, |it| it.start_dash(cx.session.ticks()));
        } else if !should_simulate(cx.session, cx.entity) {
            cx.set_flag(EntityFlag::HasDashCooldown, false);
        }
    }

    /// When it last sat down or stood up. The number is negative while it sits.
    pub fn set_last_pose_tick(&self, cx: Cx, tick: i64) {
        cx.session.change_vehicle(cx.entity, |it| it.set_last_pose_tick(tick));
    }
}

#[derive(Default)]
pub struct CamelHuskEntity {
    parent: CamelEntity,
}

impl EntityClass for CamelHuskEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::CAMEL_HUSK_FOOD)
    }
}
