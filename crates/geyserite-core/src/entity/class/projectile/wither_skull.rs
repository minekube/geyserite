//! The skulls that withers shoot
//!
//! Ported from: org/geysermc/geyser/entity/type/WitherSkullEntity.java

use super::super::{Cx, EntityClass, Field, Rotation};
use super::FireballEntity;
use crate::entity::{vanilla_definition, Vec3f};

/// The blue skull, which is an own entity on Bedrock
pub const DANGEROUS_SKULL: &str = "minecraft:wither_skull_dangerous";

#[derive(Default)]
pub struct WitherSkullEntity {
    parent: FireballEntity,
    is_dangerous: Field<bool>,
}

impl EntityClass for WitherSkullEntity {
    inherit!();

    fn move_absolute_immediate(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        self.parent.move_ahead(cx, 1, position, rotation, on_ground, teleported);
    }

    fn drag(&self, cx: Cx) -> f32 {
        if self.is_dangerous.get() {
            0.73
        } else {
            self.parent.drag(cx)
        }
    }
}

impl WitherSkullEntity {
    pub fn set_dangerous(&self, cx: Cx, dangerous: bool) {
        if self.is_dangerous.replace(dangerous) != dangerous {
            let usual = cx.definition().identifier_for(cx.session.protocol_version());
            let identifier = if dangerous { DANGEROUS_SKULL } else { usual };
            if let Some(entity) = cx.entity.as_network_entity() {
                entity.set_bedrock_definition(vanilla_definition(identifier));
                cx.class().despawn(cx);
                // On purpose with all of its metadata. Java only sends what changed, so there it loses its size and name.
                cx.class().spawn(cx);
                cx.session.camera_view().on_entity_respawned(cx.entity);
            }
        }
    }
}
