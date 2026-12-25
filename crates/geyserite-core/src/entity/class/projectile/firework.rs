//! Firework rockets, which also boost players with an elytra
//!
//! Ported from: org/geysermc/geyser/entity/type/FireworkEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::ItemStackJava;

use super::super::items::item_tag;
use super::super::{Cx, EntityClass, Field, Rotation};
use super::ProjectileEntity;
use crate::entity::Vec3f;

#[derive(Default)]
pub struct FireworkEntity {
    parent: ProjectileEntity,
    is_attached: Field<bool>,
    is_shot_at_angle: Field<bool>,
}

impl EntityClass for FireworkEntity {
    inherit!();

    fn tick(&self, cx: Cx) {
        // An attached rocket is moved by the entity it is attached to
        if cx.removed_in_void() || cx.base().vehicle().is_some() || self.is_attached.get() {
            return;
        }
        let mut motion = cx.base().motion();
        // Rockets become faster while they fly, but not those of a crossbow or dispenser
        if !self.is_shot_at_angle.get() {
            motion = Vec3f::new(motion.x * 1.15, motion.y + 0.04, motion.z * 1.15);
            cx.class().set_motion(cx, motion);
        }
        // It looks into the direction it flies
        let yaw = motion.x.atan2(motion.z).to_degrees();
        let pitch = motion.y.atan2(motion.x.hypot(motion.z)).to_degrees();
        let position = cx.base().position().add(motion);
        cx.class().move_absolute_immediate(cx, position, Rotation { yaw, pitch, head_yaw: yaw }, false, false);
    }

    fn despawn(&self, cx: Cx) {
        cx.session.despawn_firework_rocket(cx.entity.geyser_id());
        self.parent.despawn(cx);
    }
}

impl FireworkEntity {
    pub fn set_firework_item(&self, cx: Cx, item: ItemStackJava) {
        if item.is_empty() || item.data_components.is_empty() {
            return;
        }
        if let Some(tag) = item_tag(&cx.translate_item(&item)) {
            cx.put_nbt(entity_data_id::DISPLAY_FIREWORK, tag);
        }
    }

    /// Sets the entity that is boosted by the rocket.
    pub fn set_player_gliding(&self, cx: Cx, entity_id: Option<i32>) {
        self.is_attached.set(entity_id.is_some());
        cx.session.set_firework_player_gliding(cx.entity.geyser_id(), entity_id);
    }

    pub fn set_shot_at_angle(&self, _cx: Cx, is_shot_at_angle: bool) {
        self.is_shot_at_angle.set(is_shot_at_angle);
    }
}
