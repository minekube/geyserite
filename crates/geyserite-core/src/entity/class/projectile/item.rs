//! Dropped items
//!
//! Ported from: org/geysermc/geyser/entity/type/ItemEntity.java

use bedrock_protocol_rs::packet::{AddItemEntityPacket, EntityEventType};
use geyserite_protocol_java::packets::ItemStackJava;

use super::super::{Cx, EntityClass, Field, Rotation};
use super::ProjectileEntity;
use crate::entity::{base, EntityFlag, Vec3f};
use crate::level::block::{get_slipperiness, get_water_level};

pub struct ItemEntity {
    parent: ProjectileEntity,
    /// It is only translated when it is sent
    item: Field<Option<ItemStackJava>>,
    /// -1 is no water
    water_level: Field<Option<i32>>,
}

impl Default for ItemEntity {
    fn default() -> Self {
        Self { parent: ProjectileEntity::default(), item: Field::default(), water_level: Field::default() }
    }
}

impl EntityClass for ItemEntity {
    inherit!();

    fn spawn(&self, cx: Cx) {
        // It comes with the metadata
        let Some(item) = self.item.get() else {
            return;
        };
        let base = cx.base();
        base.set_valid(true);
        let position = base::spawn_position(cx.session, cx.entity.bedrock_position());
        let motion = base.motion();
        cx.session.send_packet(&AddItemEntityPacket {
            unique_entity_id: base.geyser_id() as i64,
            runtime_entity_id: base.geyser_id(),
            item_in_hand: cx.translate_item(&item).to_item_data(),
            position: (position.x, position.y, position.z),
            motion: (motion.x, motion.y, motion.z),
            metadata: base.take_entity_data(),
            from_fishing: false,
        });
    }

    fn tick(&self, cx: Cx) {
        let base = cx.base();
        if cx.removed_in_void() || base.vehicle().is_some() || cx.class().is_in_water(cx) {
            return;
        }
        let motion = base.motion();
        if !base.is_on_ground() || motion.x * motion.x + motion.z * motion.z > 0.00001 {
            let motion = motion.down(cx.class().gravity(cx));
            base.set_motion(motion);
            cx.move_immediate(base.position().add(motion), base.is_on_ground());
            let drag = cx.class().drag(cx);
            base.set_motion(Vec3f::new(motion.x * drag, motion.y * 0.98, motion.z * drag));
        }
    }

    fn move_absolute_immediate(&self, cx: Cx, position: Vec3f, _rotation: Rotation, on_ground: bool, teleported: bool) {
        let offset = cx.definition().offset;
        // In a full block of water it would float above it
        cx.base().set_offset(if self.water_level.get() == Some(0) { -offset } else { offset });
        self.parent.move_absolute_immediate(cx, position, Rotation::default(), on_ground, teleported);
        self.water_level.set(get_water_level(cx.block_at(position)));
    }

    fn gravity(&self, cx: Cx) -> f32 {
        // The server calculates the way in water and lava for us
        if cx.flag(EntityFlag::HasGravity) && !cx.base().is_on_ground() && !cx.class().is_in_water(cx) {
            0.04
        } else {
            0.0
        }
    }

    fn drag(&self, cx: Cx) -> f32 {
        if cx.base().is_on_ground() {
            get_slipperiness(cx.block_at(cx.base().position().down(1.0))) * 0.98
        } else {
            0.98
        }
    }

    fn is_in_water(&self, _cx: Cx) -> bool {
        self.water_level.get().is_some()
    }
}

impl ItemEntity {
    pub fn set_item(&self, cx: Cx, item: ItemStackJava) {
        let Some(previous) = self.item.replace(Some(item.clone())) else {
            cx.class().spawn(cx);
            return;
        };
        if previous == item {
            return;
        }
        let (previous, item) = (cx.translate_item(&previous), cx.translate_item(&item));
        if previous.is_same_item(&item) {
            if previous.count != item.count {
                cx.play_entity_event(EntityEventType::UpdateItemStackSize, item.count.into());
            }
        } else {
            cx.class().despawn(cx);
            cx.class().spawn(cx);
            cx.session.camera_view().on_entity_respawned(cx.entity);
        }
    }
}
