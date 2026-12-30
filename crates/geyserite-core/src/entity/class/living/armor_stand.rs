//! Armor stands
//!
//! Ported from: org/geysermc/geyser/entity/type/living/ArmorStandEntity.java

use std::sync::Arc;

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{armor_stand_definition, Cx, EntityClass, Field, Rotation};
use super::LivingEntity;
use crate::entity::{riding, Entity, EntityFlag, EquipmentSlot, NetworkEntity, SpawnContext, Vec3f};
use crate::inventory::GeyserItemStack;
use crate::origin::Shift;
use crate::util::math::wrap_degrees_f32;
use crate::util::InteractionResult;

#[derive(Default)]
pub struct ArmorStandEntity {
    parent: LivingEntity,
    is_marker: Field<bool>,
    is_invisible: Field<bool>,
    is_small: Field<bool>,
    /// The name of an invisible entity is hidden on Bedrock. If the armor stand has a name and
    /// armor, the name is shown by a second one.
    name_tag: Field<Option<Arc<NetworkEntity>>>,
    is_name_tag: Field<bool>,
    /// Whether only the name is shown. The armor stand has no size then, so it has to be higher.
    needs_offset: Field<bool>,
    /// Whether it has to be moved after the next metadata update
    needs_move: Field<bool>,
}

impl EntityClass for ArmorStandEntity {
    inherit!();

    fn spawn(&self, cx: Cx) {
        cx.base().set_offset(self.y_offset(cx));
        self.parent.spawn(cx);
    }

    fn despawn(&self, cx: Cx) {
        self.remove_name_tag(cx);
        self.parent.despawn(cx);
    }

    fn shift(&self, cx: Cx, by: Shift) {
        self.parent.shift(cx, by);
        if let Some(name_tag) = self.name_tag.get() {
            let tag = Cx::new(cx.session, name_tag.as_ref());
            tag.class().shift(tag, by);
        }
    }

    fn show_again(&self, cx: Cx) {
        self.parent.show_again(cx);
        if let Some(name_tag) = self.name_tag.get() {
            let tag = Cx::new(cx.session, name_tag.as_ref());
            tag.class().show_again(tag);
        }
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        cx.class().move_absolute_raw(cx, cx.base().position().add(delta), rotation, on_ground, false);
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        if let Some(name_tag) = self.name_tag.get() {
            let tag = Cx::new(cx.session, name_tag.as_ref());
            tag.class().move_absolute_raw(tag, position, rotation, on_ground, teleported);
        }
        cx.base().set_offset(self.y_offset(cx));
        let yaw = rotation.yaw;
        let rotation = Rotation { yaw, pitch: yaw, head_yaw: yaw };
        self.parent.move_absolute_raw(cx, position, rotation, on_ground, teleported);
    }

    fn bedrock_rotation(&self, cx: Cx) -> Vec3f {
        let yaw = cx.base().yaw();
        Vec3f::new(yaw, yaw, yaw)
    }

    fn set_custom_name(&self, cx: Cx, name: Option<String>) {
        self.parent.set_custom_name(cx, name);
        self.update_name_tag(cx, false);
    }

    fn set_custom_name_visible(&self, cx: Cx, visible: bool) {
        self.parent.set_custom_name_visible(cx, visible);
        self.update_name_tag(cx, false);
    }

    fn set_invisible(&self, cx: Cx, invisible: bool) {
        if !self.is_name_tag.get() {
            self.is_invisible.set(invisible);
            self.update_name_tag(cx, false);
        }
    }

    fn set_equipment(&self, cx: Cx, slot: EquipmentSlot, item: GeyserItemStack) {
        self.parent.set_equipment(cx, slot, item);
        if !matches!(slot, EquipmentSlot::Body | EquipmentSlot::Saddle) {
            self.update_name_tag(cx, true);
        }
    }

    fn update_bedrock_metadata(&self, cx: Cx) {
        if let Some(name_tag) = self.name_tag.get() {
            Cx::new(cx.session, name_tag.as_ref()).update_bedrock_metadata();
        }
        self.parent.update_bedrock_metadata(cx);
        if self.needs_move.replace(false) {
            let base = cx.base();
            cx.class().move_absolute_raw(cx, base.position(), cx.rotation(), base.is_on_ground(), true);
        }
    }

    fn interact_at(&self, cx: Cx, hand: Hand) -> InteractionResult {
        if self.is_marker.get() || cx.is(&cx.item_in_hand(hand), "name_tag") {
            InteractionResult::Pass
        } else {
            InteractionResult::Consume
        }
    }

    // The client makes the box smaller by itself, but the passengers have to sit lower
    fn bounding_box_width(&self, cx: Cx) -> f32 {
        self.parent.bounding_box_width(cx) * self.java_scale()
    }

    fn bounding_box_height(&self, cx: Cx) -> f32 {
        self.parent.bounding_box_height(cx) * self.java_scale()
    }
}

impl ArmorStandEntity {
    pub fn is_marker(&self) -> bool {
        self.is_marker.get()
    }

    /// How much higher the entity is, so that its name is at the right place
    pub fn y_offset(&self, cx: Cx) -> f32 {
        if !self.needs_offset.get() || self.is_marker.get() || self.name_tag.get().is_some() {
            0.0
        } else {
            cx.definition().height * self.java_scale()
        }
    }

    fn java_scale(&self) -> f32 {
        if self.is_small.get() {
            0.5
        } else {
            1.0
        }
    }

    pub fn set_armor_stand_flags(&self, cx: Cx, flags: i8) {
        let is_small = flags & 0x01 != 0;
        let is_marker = flags & 0x10 != 0;
        let size_changed = self.is_small.replace(is_small) != is_small;
        if size_changed {
            riding::update_seats(cx.session, cx.entity);
        }
        let marker_changed = self.is_marker.replace(is_marker) != is_marker;
        if marker_changed {
            if is_marker {
                cx.set_dimensions(0.0, 0.0);
            } else {
                cx.set_dimensions(cx.definition().width, cx.definition().height);
            }
            riding::update_own_seat(cx.session, cx.entity);
        }
        if size_changed || marker_changed {
            if self.needs_offset.get() {
                self.needs_move.set(true);
            } else if let Some(name_tag) = self.name_tag.get() {
                if let Some(armor_stand) = name_tag.class().find::<Self>() {
                    armor_stand.needs_move.set(true);
                }
            }
            self.update_name_tag(cx, false);
        }

        // Only a resource pack knows these
        cx.set_flag(EntityFlag::Angry, flags & 0x04 == 0); // Has arms
        cx.set_flag(EntityFlag::Admiring, flags & 0x08 != 0); // Has no base plate
        cx.set_flag(EntityFlag::Baby, is_small);
    }

    pub fn set_head_rotation(&self, cx: Cx, rotation: Vec3f) {
        use EntityFlag::{Charged, Interested, Powered};
        set_rotation(cx, entity_data_id::MARK_VARIANT, [Interested, Charged, Powered], rotation);
    }

    pub fn set_body_rotation(&self, cx: Cx, rotation: Vec3f) {
        use EntityFlag::{Celebrating, CelebratingSpecial, InLove};
        set_rotation(cx, entity_data_id::VARIANT, [InLove, Celebrating, CelebratingSpecial], rotation);
    }

    pub fn set_left_arm_rotation(&self, cx: Cx, rotation: Vec3f) {
        use EntityFlag::{Charging, Critical, Dancing};
        set_rotation(cx, entity_data_id::TRADE_TIER, [Charging, Critical, Dancing], rotation);
    }

    pub fn set_right_arm_rotation(&self, cx: Cx, rotation: Vec3f) {
        use EntityFlag::{Elder, Emoting, Idling};
        set_rotation(cx, entity_data_id::MAX_TRADE_TIER, [Elder, Emoting, Idling], rotation);
    }

    pub fn set_left_leg_rotation(&self, cx: Cx, rotation: Vec3f) {
        use EntityFlag::{IsIllagerCaptain, IsInUi, Lingering};
        set_rotation(cx, entity_data_id::SKIN_ID, [IsIllagerCaptain, IsInUi, Lingering], rotation);
    }

    pub fn set_right_leg_rotation(&self, cx: Cx, rotation: Vec3f) {
        use EntityFlag::{IsPregnant, Sheared, Stalking};
        set_rotation(cx, entity_data_id::HURT_DIRECTION, [IsPregnant, Sheared, Stalking], rotation);
    }

    /// Decides if the armor stand itself shows the name, or a second one.
    fn update_name_tag(&self, cx: Cx, send_metadata: bool) {
        if self.is_name_tag.get() {
            return;
        }
        let has_name = !cx.base().nametag().is_empty();
        if self.is_invisible.get() && has_name && !self.has_any_equipment(cx) {
            // Without a size, but visible because of the name
            cx.set_flag(EntityFlag::Invisible, false);
            cx.set_scale(0.0);
            self.set_needs_offset(cx, !self.is_marker.get());
            self.remove_name_tag(cx);
        } else {
            cx.set_flag(EntityFlag::Invisible, self.is_invisible.get());
            cx.set_scale(self.java_scale());
            self.set_needs_offset(cx, false);
            if self.is_invisible.get() && has_name {
                self.show_name_tag(cx);
            } else {
                self.remove_name_tag(cx);
            }
        }
        if send_metadata {
            cx.update_bedrock_metadata();
        }
    }

    fn show_name_tag(&self, cx: Cx) {
        let name_tag = self.name_tag.get().unwrap_or_else(|| {
            let context = SpawnContext::inherited(armor_stand_definition(), cx.base(), cx.base().position());
            NetworkEntity::new(cx.session, context)
        });
        let Some(armor_stand) = name_tag.class().find::<Self>() else {
            return;
        };
        self.name_tag.set(Some(name_tag.clone()));
        armor_stand.is_name_tag.set(true);
        armor_stand.is_small.set(self.is_small.get());
        armor_stand.is_marker.set(self.is_marker.get());
        armor_stand.needs_offset.set(true);

        let tag = Cx::new(cx.session, name_tag.as_ref());
        tag.put(entity_data_id::NAME, EntityDataValue::String(cx.base().nametag()));
        tag.put_byte(entity_data_id::NAMETAG_ALWAYS_SHOW, cx.base().custom_name_visible().into());
        tag.base().copy_flags(cx.base());
        tag.set_flag(EntityFlag::Invisible, false);
        // Nobody should be able to click on it
        tag.set_scale(0.0);
        tag.put_float(entity_data_id::WIDTH, 0.0);
        tag.put_float(entity_data_id::HEIGHT, 0.0);
        if !tag.base().is_valid() && cx.base().is_valid() {
            tag.class().spawn(tag);
        }
    }

    fn remove_name_tag(&self, cx: Cx) {
        if let Some(name_tag) = self.name_tag.replace(None) {
            let tag = Cx::new(cx.session, name_tag.as_ref());
            tag.class().despawn(tag);
        }
    }

    fn has_any_equipment(&self, cx: Cx) -> bool {
        [
            EquipmentSlot::Helmet,
            EquipmentSlot::Chestplate,
            EquipmentSlot::Leggings,
            EquipmentSlot::Boots,
            EquipmentSlot::MainHand,
            EquipmentSlot::OffHand,
        ]
        .into_iter()
        .any(|slot| !self.equipment(cx, slot).is_empty())
    }

    fn set_needs_offset(&self, cx: Cx, needs_offset: bool) {
        if self.needs_offset.replace(needs_offset) != needs_offset {
            self.needs_move.set(true);
            riding::update_seats(cx.session, cx.entity);
        }
    }
}

/// Bedrock has no metadata for the rotation, so a resource pack reads it from unused ones. Each
/// axis has two digits, the first digit tells which of them are over 100, and the flags which of
/// them are negative.
fn set_rotation(cx: Cx, id: u32, negative_flags: [EntityFlag; 3], rotation: Vec3f) {
    // The rotation should be used at all
    cx.set_flag(EntityFlag::Bribed, true);
    let mut hundreds = 0;
    let mut degrees = 0;
    for (axis, flag) in [rotation.x, rotation.y, rotation.z].into_iter().zip(negative_flags) {
        let axis = wrap_degrees_f32(axis) as i32;
        hundreds = hundreds << 1 | i32::from(axis.abs() >= 100);
        degrees = degrees * 100 + axis.abs() % 100;
        cx.set_flag(flag, axis < 0);
    }
    cx.put_int(id, hundreds * 1_000_000 + degrees);
}
