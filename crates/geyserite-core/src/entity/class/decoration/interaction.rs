//! Invisible entities that players can click on
//!
//! Ported from: org/geysermc/geyser/entity/type/InteractionEntity.java

use bedrock_protocol_rs::packet::{AnimateAction, AnimatePacket};
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass, Field, Root, Rotation};
use super::name_tag::NameTag;
use crate::entity::{EntityFlag, Vec3f};
use crate::origin::Shift;
use crate::util::InteractionResult;

/// Bedrock has problems with larger ones
const MAX_HEIGHT: f32 = 64.0;

#[derive(Default)]
pub struct InteractionEntity {
    parent: Root,
    /// The name of an invisible entity is hidden on Bedrock
    name_tag: NameTag,
    is_invisible: Field<bool>,
    response: Field<bool>,
}

impl EntityClass for InteractionEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Hides the armor stand, but it can still be hit
        cx.set_flag(EntityFlag::Invisible, true);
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

    fn interact(&self, cx: Cx, _hand: Hand) -> InteractionResult {
        if !self.response.get() {
            return InteractionResult::Consume;
        }
        // The client doesn't swing the arm at an armor stand by itself. The Java server does it for us.
        cx.session.send_packet(&AnimatePacket {
            action: AnimateAction::SwingArm,
            runtime_entity_id: cx.session.player_entity().geyser_id(),
            ..Default::default()
        });
        InteractionResult::Success
    }

    fn despawn(&self, cx: Cx) {
        self.name_tag.remove(cx);
        self.parent.despawn(cx);
    }

    fn shift(&self, cx: Cx, by: Shift) {
        self.parent.shift(cx, by);
        self.name_tag.shift(cx, by);
    }

    fn show_again(&self, cx: Cx) {
        self.parent.show_again(cx);
        self.name_tag.show_again(cx);
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        cx.class().move_absolute_raw(cx, cx.base().position().add(delta), rotation, on_ground, false);
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        let top = position.up(cx.base().bounding_box_height());
        self.name_tag.move_absolute(cx, top, rotation, on_ground, teleported);
        self.parent.move_absolute_raw(cx, position, rotation, on_ground, teleported);
    }

    fn update_bedrock_metadata(&self, cx: Cx) {
        self.name_tag.update(cx);
        self.parent.update_bedrock_metadata(cx);
    }
}

impl InteractionEntity {
    pub fn set_width(&self, cx: Cx, width: f32) {
        cx.set_width(width);
    }

    pub fn set_height(&self, cx: Cx, height: f32) {
        cx.set_height(height.min(MAX_HEIGHT));
        let base = cx.base();
        let top = base.position().up(base.bounding_box_height());
        self.name_tag.move_absolute(cx, top, cx.rotation(), base.is_on_ground(), true);
    }

    pub fn set_response(&self, _cx: Cx, response: bool) {
        self.response.set(response);
    }

    fn update_name_tag(&self, cx: Cx) {
        let base = cx.base();
        if base.nametag().trim().is_empty() || self.is_invisible.get() {
            self.name_tag.remove(cx);
        } else {
            let top = base.position().up(base.bounding_box_height());
            self.name_tag.show(cx, top, base.custom_name_visible());
        }
    }
}
