//! Ported from: org/geysermc/geyser/entity/type/living/animal/ArmadilloEntity.java

use std::time::Duration;

use super::super::super::{Cx, EntityClass, Field};
use super::AnimalEntity;
use crate::entity::class::FoodTag;
use crate::entity::send_dirty_entity_data;
use crate::session::cache::tags::ItemTag;

pub const STATE: &str = "armadillo_state";
pub const STATES: [&str; 5] = [
    "unrolled",
    "rolled_up",
    "rolled_up_peeking",
    "rolled_up_relaxing",
    "rolled_up_unrolling",
];
/// The states of Java, in their order
const JAVA_STATES: [&str; 4] = ["unrolled", "rolled_up", RELAXING, "rolled_up_unrolling"];
const RELAXING: &str = "rolled_up_relaxing";
const SCARED: i32 = 2;

#[derive(Default)]
pub struct ArmadilloEntity {
    parent: AnimalEntity,
    state: Field<i32>,
}

impl EntityClass for ArmadilloEntity {
    inherit!();

    fn baby_size(&self, _cx: Cx) -> f32 {
        0.6
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::ARMADILLO_FOOD)
    }
}

impl ArmadilloEntity {
    pub fn set_armadillo_state(&self, cx: Cx, state: i32) {
        self.state.set(state);
        cx.set_property_by_id(STATE, &JAVA_STATES, state);
    }

    /// It looks out of its shell for a moment.
    pub fn on_peeking(&self, cx: Cx) {
        if self.state.get() != SCARED {
            return;
        }
        cx.set_enum_property(STATE, "rolled_up_peeking");
        send_dirty_entity_data(cx.session, cx.entity);

        // Otherwise it can't peek again
        let geyser_id = cx.entity.geyser_id();
        cx.session.schedule_in_event_loop(Duration::from_millis(250), move |session| {
            let entity = session.entity_cache().read().get_entity_by_geyser_id(geyser_id);
            let Some(entity) = entity else {
                return;
            };
            let cx = Cx::new(&session, entity.as_ref());
            let is_scared = cx.class().find::<Self>().is_some_and(|armadillo| armadillo.state.get() == SCARED);
            if is_scared {
                cx.set_enum_property(STATE, RELAXING);
                send_dirty_entity_data(&session, entity.as_ref());
            }
        });
    }
}
