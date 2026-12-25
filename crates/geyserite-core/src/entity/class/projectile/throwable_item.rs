//! Projectiles that look like an item
//!
//! Ported from: org/geysermc/geyser/entity/type/ThrowableItemEntity.java
//! Ported from: org/geysermc/geyser/entity/type/AbstractWindChargeEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::{Cx, EntityClass, Field};
use super::ProjectileEntity;
use crate::entity::EntityFlag;

/// In blocks, squared
const HIDDEN_DISTANCE_WHILE_FROZEN: f32 = 12.25;

#[derive(Default)]
pub struct ThrowableItemEntity {
    parent: ProjectileEntity,
    /// For how many ticks the entity exists
    age: Field<u32>,
}

impl EntityClass for ThrowableItemEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.put_float(entity_data_id::SCALE, 0.5);
        cx.set_flag(EntityFlag::Invisible, true);
    }

    fn draw_tick(&self, cx: Cx) {
        let age = self.age.get().saturating_add(1);
        self.age.set(age);
        // It would cover the whole screen of the player who threw it
        let invisible = if cx.session.is_ticking_frozen() {
            let player = cx.session.player_entity().position();
            player.distance_squared(cx.base().position()) < HIDDEN_DISTANCE_WHILE_FROZEN
        } else {
            age < 2
        };
        if invisible != cx.flag(EntityFlag::Invisible) {
            cx.set_flag(EntityFlag::Invisible, invisible);
            cx.update_bedrock_metadata();
        }
        self.parent.draw_tick(cx);
    }

    // Only `draw_tick` decides about it, like `checkVisibility` in Java
    fn set_invisible(&self, _cx: Cx, _invisible: bool) {}
}

/// Wind charges are no items on Java, but they have to be hidden at first as well.
#[derive(Default)]
pub struct AbstractWindChargeEntity {
    parent: ThrowableItemEntity,
}

impl EntityClass for AbstractWindChargeEntity {
    inherit!();

    // Not even water slows them down
    fn drag(&self, _cx: Cx) -> f32 {
        1.0
    }
}
