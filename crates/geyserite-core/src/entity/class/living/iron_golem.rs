//! Ported from: org/geysermc/geyser/entity/type/living/IronGolemEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass};
use super::{LivingEntity, MobEntity};
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::util::InteractionResult;

#[derive(Default)]
pub struct IronGolemEntity {
    parent: MobEntity,
}

impl EntityClass for IronGolemEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // A resource pack shows the cracks because of this
        cx.set_flag(EntityFlag::Bribed, true);
        // Otherwise the cracks are black
        cx.put_byte(entity_data_id::COLOR_2, 0);
        // Java doesn't send it for a new one, and the cracks depend on it
        if let Some(living) = cx.class().find::<LivingEntity>() {
            living.set_max_health(100.0);
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if !cx.is(item, "iron_ingot") {
            return self.parent.mob_interact(cx, hand, item);
        }
        if self.health(cx) < self.max_health(cx) {
            InteractionResult::Success
        } else {
            InteractionResult::Pass
        }
    }
}
