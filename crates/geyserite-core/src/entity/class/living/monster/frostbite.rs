//! Frostbites, zombies that also throw ice balls
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/FrostbiteEntity.java

use geyserite_api::EntityPropertyValue;

use super::super::super::{Cx, EntityClass, Field};
use super::ZombieEntity;

/// Picks the animation for throwing. Java doesn't send it: the server only shows a throw as an ice
/// ball of the frostbite, followed by a swing.
pub const IS_RANGED_MODE: &str = "is_ranged_mode";

#[derive(Default)]
pub struct FrostbiteEntity {
    parent: ZombieEntity,
    ranged_attack_pending: Field<bool>,
}

impl EntityClass for FrostbiteEntity {
    inherit!();

    fn use_arm_swing_attack(&self, cx: Cx) -> bool {
        // The client needs to know the mode before the animation starts
        cx.set_property(IS_RANGED_MODE, EntityPropertyValue::Boolean(self.ranged_attack_pending.replace(false)));
        cx.update_bedrock_metadata();
        true
    }
}

impl FrostbiteEntity {
    /// An ice ball of this one was spawned, so the swing that follows is a throw.
    pub fn mark_ranged_attack(&self) {
        self.ranged_attack_pending.set(true);
    }
}
