//! Fireballs of ghasts, blazes and the ender dragon
//!
//! Ported from: org/geysermc/geyser/entity/type/FireballEntity.java

use super::super::{Cx, EntityClass, Rotation};
use super::ProjectileEntity;
use crate::entity::Vec3f;

/// How many ticks the fireball is ahead of Java on Bedrock
const FUTURE_TICKS: u32 = 3;

#[derive(Default)]
pub struct FireballEntity {
    parent: ProjectileEntity,
}

impl EntityClass for FireballEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // The motion of the spawn packet is ignored, the server sends the real one after it
        cx.base().set_motion(Vec3f::zero());
    }

    fn move_absolute_immediate(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        self.move_ahead(cx, FUTURE_TICKS, position, rotation, on_ground, teleported);
    }

    fn tick(&self, cx: Cx) {
        if !cx.removed_in_void() && cx.base().vehicle().is_none() {
            let position = fly(cx, cx.base().position());
            cx.move_immediate(position, false);
        }
    }
}

impl FireballEntity {
    /// Sends the position that the fireball will have in some ticks.
    pub fn move_ahead(
        &self,
        cx: Cx,
        ticks: u32,
        position: Vec3f,
        rotation: Rotation,
        on_ground: bool,
        teleported: bool,
    ) {
        let motion = cx.base().motion();
        let future_position = (0..ticks).fold(position, |position, _| fly(cx, position));
        self.parent.move_absolute_immediate(cx, future_position, rotation, on_ground, teleported);
        cx.base().set_position(position);
        cx.base().set_motion(motion);
    }
}

/// Returns where the fireball is a tick later, and slows it down.
fn fly(cx: Cx, position: Vec3f) -> Vec3f {
    let motion = cx.base().motion();
    cx.base().set_motion(motion.mul(cx.class().drag(cx)));
    position.add(motion)
}
