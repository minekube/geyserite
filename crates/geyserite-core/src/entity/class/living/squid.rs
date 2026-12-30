//! Ported from: org/geysermc/geyser/entity/type/living/SquidEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/GlowSquidEntity.java

use super::super::{Cx, EntityClass, Field, Rotation};
use super::{AgeableEntity, LivingEntity};
use crate::entity::{EntityFlag, Vec3f};
use crate::origin::Shift;

/// Java squids turn into the direction they swim to on the client
#[derive(Default)]
pub struct SquidEntity {
    parent: AgeableEntity,
    target_pitch: Field<f32>,
    target_yaw: Field<f32>,
    last_block: Field<Option<(i32, i32, i32)>>,
    in_water: Field<bool>,
}

impl EntityClass for SquidEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        self.last_block.set(Some(cx.base().position().block()));
    }

    fn shift(&self, cx: Cx, by: Shift) {
        self.parent.shift(cx, by);
        self.last_block.set(self.last_block.get().map(|block| by.block(block)));
    }

    fn tick(&self, cx: Cx) {
        let base = cx.base();
        let (pitch, yaw) = (base.pitch(), base.yaw());
        if self.in_water.get() {
            base.set_pitch(pitch + (self.target_pitch.get() - pitch) * 0.1);
            base.set_yaw(yaw + (self.target_yaw.get() - yaw) * 0.1);
        } else {
            base.set_pitch(pitch + (-90.0 - pitch) * 0.02);
        }
        if let Some(living) = cx.class().find::<LivingEntity>() {
            living.show_rotation(cx, base.pitch() != pitch, base.yaw() != yaw);
        }
        self.parent.tick(cx);
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        self.parent.move_relative_raw(cx, delta, rotation, on_ground);
        self.check_in_water(cx);
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        self.parent.move_absolute_raw(cx, position, rotation, on_ground, teleported);
        self.check_in_water(cx);
    }

    fn set_yaw(&self, cx: Cx, yaw: f32) {
        // Out of the water, it looks where the server says
        if !self.in_water.get() {
            cx.base().set_yaw(yaw);
        }
    }

    // Java ignores these two as well
    fn set_pitch(&self, _cx: Cx, _pitch: f32) {}

    // As in Java
    fn set_head_yaw(&self, _cx: Cx, _head_yaw: f32) {}

    fn set_motion(&self, cx: Cx, motion: Vec3f) {
        self.parent.set_motion(cx, motion);
        self.target_pitch.set(-motion.x.hypot(motion.z).atan2(motion.y).to_degrees());
        self.target_yaw.set(-motion.x.atan2(motion.z).to_degrees());
    }

    fn bedrock_rotation(&self, cx: Cx) -> Vec3f {
        let yaw = cx.base().yaw();
        Vec3f::new(cx.base().pitch(), yaw, yaw)
    }

    fn can_be_leashed(&self, _cx: Cx) -> bool {
        true
    }
}

impl SquidEntity {
    fn check_in_water(&self, cx: Cx) {
        let block = Some(cx.base().position().block());
        if self.last_block.replace(block) != block {
            self.in_water.set(!cx.flag(EntityFlag::Riding) && self.is_in_water(cx));
        }
    }
}

#[derive(Default)]
pub struct GlowSquidEntity {
    parent: SquidEntity,
}

impl EntityClass for GlowSquidEntity {
    inherit!();
}
