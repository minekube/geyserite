//! Arrows and tridents
//!
//! Ported from: org/geysermc/geyser/entity/type/AbstractArrowEntity.java
//! Ported from: org/geysermc/geyser/entity/type/ArrowEntity.java
//! Ported from: org/geysermc/geyser/entity/type/TridentEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::data::EntityType;

use super::super::{Cx, EntityClass, Field};
use super::ProjectileEntity;
use crate::entity::EntityFlag;
use crate::inventory::potion::Potion;

#[derive(Default)]
pub struct AbstractArrowEntity {
    parent: ProjectileEntity,
    in_ground: Field<bool>,
}

impl EntityClass for AbstractArrowEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // The resource pack shows another texture for this
        cx.set_flag(EntityFlag::Bribed, cx.java_type() == EntityType::SpectralArrow);
    }

    fn tick(&self, cx: Cx) {
        if !self.in_ground.get() {
            self.parent.tick(cx);
        }
    }

    // Empty in Java too. The client turns arrows by itself, the rotation from the server would be wrong.
    fn set_yaw(&self, _cx: Cx, _yaw: f32) {}
    // As in Java
    fn set_pitch(&self, _cx: Cx, _pitch: f32) {}
    // As in Java
    fn set_head_yaw(&self, _cx: Cx, _head_yaw: f32) {}

    fn gravity(&self, cx: Cx) -> f32 {
        if cx.flag(EntityFlag::HasGravity) {
            0.05
        } else {
            0.0
        }
    }

    fn drag(&self, cx: Cx) -> f32 {
        if cx.class().is_in_water(cx) {
            0.6
        } else {
            0.99
        }
    }
}

impl AbstractArrowEntity {
    pub fn set_arrow_flags(&self, cx: Cx, flags: i8) {
        cx.set_flag(EntityFlag::Critical, flags & 0x01 != 0);
    }

    pub fn set_in_ground(&self, _cx: Cx, in_ground: bool) {
        self.in_ground.set(in_ground);
    }
}

#[derive(Default)]
pub struct ArrowEntity {
    parent: AbstractArrowEntity,
}

impl EntityClass for ArrowEntity {
    inherit!();
}

impl ArrowEntity {
    pub fn set_potion_effect_color(&self, cx: Cx, color: i32) {
        // -1 is no color, and Bedrock doesn't know the alpha channel
        let tip = if color == -1 { 0 } else { Potion::color_to_tipped_arrow_id(color & 0xff_ffff) };
        cx.put_byte(entity_data_id::CUSTOM_DISPLAY, tip);
    }
}
