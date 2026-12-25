//! Ported from: org/geysermc/geyser/entity/type/living/monster/cubemob/MagmaCubeEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::super::{Cx, EntityClass, Rotation};
use super::AbstractCubeEntity;
use crate::entity::Vec3f;

#[derive(Default)]
pub struct MagmaCubeEntity {
    parent: AbstractCubeEntity,
}

impl EntityClass for MagmaCubeEntity {
    inherit!();

    fn is_enemy(&self, _cx: Cx) -> bool {
        true
    }

    /// The smallest ones are no babies in Java
    fn is_baby(&self, _cx: Cx) -> bool {
        false
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        update_jump(cx, on_ground);
        self.parent.move_relative_raw(cx, delta, rotation, on_ground);
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        update_jump(cx, on_ground);
        self.parent.move_absolute_raw(cx, position, rotation, on_ground, teleported);
    }
}

/// It stretches while it jumps and gets flat when it lands.
fn update_jump(cx: Cx, on_ground: bool) {
    if on_ground != cx.base().is_on_ground() {
        cx.put_byte(entity_data_id::CLIENT_EVENT, if on_ground { 1 } else { 2 });
        cx.update_bedrock_metadata();
    }
}
