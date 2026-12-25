//! Display entities, of which Bedrock can only show text
//!
//! Ported from: org/geysermc/geyser/entity/type/DisplayBaseEntity.java
//! Ported from: org/geysermc/geyser/entity/type/TextDisplayEntity.java

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

use super::super::{Cx, EntityClass, Field, Root, Rotation};
use super::name_tag::NameTag;
use crate::entity::{riding, Vec3f};
use crate::translator::text::{convert_component_to_plain_text, convert_message};
use crate::util::nbt_map::Compound;

const LINE_HEIGHT_OFFSET: f32 = 0.1414;

#[derive(Default)]
pub struct DisplayBaseEntity {
    parent: Root,
    translation: Field<Vec3f>,
}

impl EntityClass for DisplayBaseEntity {
    inherit!();
}

impl DisplayBaseEntity {
    pub fn translation(&self) -> Vec3f {
        self.translation.get()
    }

    pub fn set_translation(&self, cx: Cx, translation: Vec3f) {
        if self.translation.replace(translation) == translation {
            return;
        }
        if cx.base().vehicle().is_some() {
            riding::update_own_seat(cx.session, cx.entity);
        } else {
            cx.put_vector(entity_data_id::SEAT_OFFSET, translation);
            let base = cx.base();
            cx.class().move_absolute_raw(cx, base.position(), cx.rotation(), base.is_on_ground(), true);
        }
    }
}

#[derive(Default)]
pub struct TextDisplayEntity {
    parent: DisplayBaseEntity,
    /// The custom name, as the name of the entity itself is the text
    name_tag: NameTag,
    is_invisible: Field<bool>,
    line_count: Field<u32>,
}

impl EntityClass for TextDisplayEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Only the name of the armor stand is there
        cx.put_nbt(entity_data_id::HITBOX, Compound::new());
        cx.put_float(entity_data_id::SCALE, 0.0);
        cx.put_byte(entity_data_id::NAMETAG_ALWAYS_SHOW, 1);
    }

    fn set_invisible(&self, cx: Cx, invisible: bool) {
        self.is_invisible.set(invisible);
        self.update_name_tag(cx);
    }

    fn set_custom_name(&self, cx: Cx, name: Option<String>) {
        self.parent.set_custom_name(cx, name);
        self.update_name_tag(cx);
    }

    fn set_custom_name_visible(&self, cx: Cx, visible: bool) {
        self.parent.set_custom_name_visible(cx, visible);
        self.update_name_tag(cx);
    }

    fn despawn(&self, cx: Cx) {
        self.name_tag.remove(cx);
        self.parent.despawn(cx);
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        self.name_tag.move_relative(cx, delta, rotation, on_ground);
        self.parent.move_relative_raw(cx, delta, rotation, on_ground);
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        let name_position = position.down(LINE_HEIGHT_OFFSET);
        self.name_tag.move_absolute(cx, name_position, rotation, on_ground, teleported);
        self.parent.move_absolute_raw(cx, position, rotation, on_ground, teleported);
    }

    fn update_bedrock_metadata(&self, cx: Cx) {
        self.name_tag.update(cx);
        self.parent.update_bedrock_metadata(cx);
    }
}

impl TextDisplayEntity {
    pub fn translation(&self) -> Vec3f {
        self.parent.translation()
    }

    pub fn line_count(&self) -> u32 {
        self.line_count.get()
    }

    pub fn set_text(&self, cx: Cx, text: String) {
        let locale = cx.session.locale();
        cx.put(entity_data_id::NAME, EntityDataValue::String(convert_message(&text, &locale)));

        let plain = convert_component_to_plain_text(&text, &locale);
        // Lines at the end that are empty don't count
        let line_count = plain.trim_end_matches('\n').split('\n').count() as u32;
        if self.line_count.replace(line_count) != line_count {
            let base = cx.base();
            base.set_offset(-0.6 + LINE_HEIGHT_OFFSET * line_count as f32);
            cx.class().move_absolute_raw(cx, base.position(), cx.rotation(), base.is_on_ground(), false);
        }
    }

    fn update_name_tag(&self, cx: Cx) {
        let base = cx.base();
        // Other than the text, the name has to be marked as visible
        if base.nametag().trim().is_empty() || self.is_invisible.get() || !base.custom_name_visible() {
            self.name_tag.remove(cx);
        } else {
            self.name_tag.show(cx, base.position().down(LINE_HEIGHT_OFFSET), true);
        }
    }
}
