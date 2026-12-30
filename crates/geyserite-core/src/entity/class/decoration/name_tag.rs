//! An armor stand without a size that shows a name next to another entity
//!
//! Ported from: org/geysermc/geyser/entity/type/InteractionEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/ArmorStandEntity.java

use std::sync::Arc;

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

use super::super::{Cx, Field, Rotation};
use crate::entity::{EntityDefinition, JavaEntityType, NetworkEntity, SpawnContext, Vec3f, ENTITY_DEFINITIONS};
use crate::origin::Shift;
use crate::util::nbt_map::Compound;

#[derive(Default)]
pub struct NameTag {
    armor_stand: Field<Option<Arc<NetworkEntity>>>,
}

impl NameTag {
    /// Shows the name of the entity from the next metadata update on.
    pub fn show(&self, cx: Cx, position: Vec3f, always_show: bool) {
        let armor_stand = match self.armor_stand.get() {
            Some(armor_stand) => armor_stand,
            None => {
                let context = SpawnContext::inherited(armor_stand_definition(), cx.base(), position);
                let armor_stand = NetworkEntity::new(cx.session, context);
                self.armor_stand.set(Some(armor_stand.clone()));
                armor_stand
            }
        };
        let tag = Cx::new(cx.session, armor_stand.as_ref());
        tag.put(entity_data_id::NAME, EntityDataValue::String(cx.base().nametag()));
        tag.put_byte(entity_data_id::NAMETAG_ALWAYS_SHOW, always_show.into());
        tag.hide_body();
    }

    pub fn remove(&self, cx: Cx) {
        if let Some(armor_stand) = self.armor_stand.replace(None) {
            let tag = Cx::new(cx.session, armor_stand.as_ref());
            tag.class().despawn(tag);
        }
    }

    /// Spawns the name, or sends what changed.
    pub fn update(&self, cx: Cx) {
        if let Some(armor_stand) = self.armor_stand.get() {
            let tag = Cx::new(cx.session, armor_stand.as_ref());
            if tag.base().is_valid() {
                tag.update_bedrock_metadata();
            } else {
                tag.class().spawn(tag);
            }
        }
    }

    pub fn show_again(&self, cx: Cx) {
        if let Some(armor_stand) = self.armor_stand.get() {
            let tag = Cx::new(cx.session, armor_stand.as_ref());
            tag.class().show_again(tag);
        }
    }

    pub fn shift(&self, cx: Cx, by: Shift) {
        if let Some(armor_stand) = self.armor_stand.get() {
            let tag = Cx::new(cx.session, armor_stand.as_ref());
            tag.class().shift(tag, by);
        }
    }

    pub fn move_absolute(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        if let Some(armor_stand) = self.armor_stand.get() {
            let tag = Cx::new(cx.session, armor_stand.as_ref());
            tag.class().move_absolute_raw(tag, position, rotation, on_ground, teleported);
        }
    }

    pub fn move_relative(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        if let Some(armor_stand) = self.armor_stand.get() {
            let tag = Cx::new(cx.session, armor_stand.as_ref());
            tag.class().move_relative_raw(tag, delta, rotation, on_ground);
        }
    }
}

pub fn armor_stand_definition() -> &'static EntityDefinition {
    ENTITY_DEFINITIONS.get(JavaEntityType::ArmorStand).expect("the table has armor stands")
}

impl Cx<'_> {
    /// Only the name of the armor stand stays visible, and nobody can touch it.
    pub fn hide_body(self) {
        self.set_scale(0.0);
        self.put_float(entity_data_id::WIDTH, 0.0);
        self.put_float(entity_data_id::HEIGHT, 0.0);
        self.put_nbt(entity_data_id::HITBOX, Compound::new());
    }
}
