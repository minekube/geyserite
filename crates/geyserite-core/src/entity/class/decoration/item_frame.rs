//! Item frames, which are entities on Java and blocks on Bedrock
//!
//! Ported from: org/geysermc/geyser/entity/type/ItemFrameEntity.java

use std::collections::HashSet;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{UpdateBlockFlag, UpdateBlockPacket};
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::clientbound::Direction;
use geyserite_protocol_java::packets::serverbound::Hand;
use geyserite_protocol_java::packets::ItemStackJava;
use nbtx::Value;

use super::super::{Cx, EntityClass, Field};
use super::HangingEntity;
use crate::entity::Entity;
use crate::origin::Shift;
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::util::block_entity_utils::update_block_entity;
use crate::util::nbt_map::Compound;
use crate::util::InteractionResult;

pub struct ItemFrameEntity {
    parent: HangingEntity,
    /// The block it is on Bedrock. That one stays, even if the server moves the entity.
    block: Field<(i32, i32, i32)>,
    direction: Field<Direction>,
    /// It is only translated when it is sent. There can be hundreds of frames, like for a picture of maps.
    held_item: Field<Option<ItemStackJava>>,
    /// In degrees
    rotation: Field<f32>,
    changed: Field<bool>,
}

impl Default for ItemFrameEntity {
    fn default() -> Self {
        Self {
            parent: HangingEntity::default(),
            block: Field::default(),
            // The server only sends another direction
            direction: Field::new(Direction::South),
            held_item: Field::default(),
            rotation: Field::default(),
            changed: Field::new(true),
        }
    }
}

impl EntityClass for ItemFrameEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        // It has none, as it isn't an entity for Bedrock
        self.block.set(cx.base().position().block());
    }

    fn spawn(&self, cx: Cx) {
        cx.session.item_frame_cache().write().insert(self.block.get(), cx.entity.geyser_id());
        cx.base().set_valid(true);
        self.update_block(cx, true);
    }

    fn despawn(&self, cx: Cx) {
        let position = self.block.get();
        send_block(cx, position, cx.session.bedrock_block_id(0));
        let mut item_frames = cx.session.item_frame_cache().write();
        if item_frames.get(&position) == Some(&cx.entity.geyser_id()) {
            item_frames.remove(&position);
        }
        cx.base().set_valid(false);
    }

    fn shift(&self, cx: Cx, by: Shift) {
        self.parent.shift(cx, by);
        self.block.set(by.block(self.block.get()));
    }

    /// Nothing, as it comes with its chunk. No Java counterpart: there the 0/0 of a player never moves
    fn show_again(&self, _cx: Cx) {}

    fn set_direction(&self, _cx: Cx, direction: Direction) {
        self.direction.set(direction);
        self.changed.set(true);
    }

    fn update_bedrock_metadata(&self, cx: Cx) {
        if cx.base().is_valid() {
            self.update_block(cx, false);
        }
    }

    fn interact(&self, cx: Cx, hand: Hand) -> InteractionResult {
        if self.held_item.with(|item| item.is_none()) && cx.item_in_hand(hand).is_empty() {
            InteractionResult::Pass
        } else {
            InteractionResult::Success
        }
    }
}

/// The item frame that the client has as a block at the position
///
/// Ported from: `ItemFrameEntity.getItemFrameEntity`
pub fn item_frame_at(session: &GeyserSession, position: (i32, i32, i32)) -> Option<Arc<dyn Entity>> {
    let geyser_id = *session.item_frame_cache().read().get(&position)?;
    session.entity_cache().read().get_entity_by_geyser_id(geyser_id)
}

impl ItemFrameEntity {
    /// The item in the frame, for picking it
    pub fn held_item(&self) -> Option<ItemStackJava> {
        self.held_item.get()
    }

    pub fn set_item_in_frame(&self, _cx: Cx, item: ItemStackJava) {
        if item.is_empty() {
            self.changed.set(self.held_item.replace(None).is_some() || self.changed.get());
            return;
        }
        self.held_item.set(Some(item));
        self.changed.set(true);
    }

    pub fn set_item_rotation(&self, _cx: Cx, rotation: i32) {
        self.rotation.set((rotation * 45) as f32);
        self.changed.set(self.changed.get() || self.held_item.with(|item| item.is_some()));
    }

    /// Sends the frame, if something changed or the client could have forgotten it.
    pub fn update_block(&self, cx: Cx, force: bool) {
        if !self.changed.replace(false) && !force {
            return;
        }
        let (x, y, z) = self.block.get();
        let is_glowing = cx.java_type() == EntityType::GlowItemFrame;
        let facing = self.direction.get();
        let block = cx.session.block_mappings().and_then(|mappings| mappings.item_frame(is_glowing, facing));
        if let Some(block) = block {
            send_block(cx, (x, y, z), block);
        }

        let id = if is_glowing { "GlowItemFrame" } else { "ItemFrame" };
        let mut tag = Compound::from([
            ("x".to_string(), Value::Int(x)),
            ("y".to_string(), Value::Int(y)),
            ("z".to_string(), Value::Int(z)),
            ("isMovable".to_string(), Value::Byte(1)),
            ("id".to_string(), Value::String(id.to_string())),
        ]);
        if let Some(item) = self.held_item.get() {
            let item = ItemTranslator::item_frame_tag(cx.session, &(&item).into());
            tag.insert("Item".to_string(), Value::Compound(item));
            tag.insert("ItemDropChance".to_string(), Value::Float(1.0));
            tag.insert("ItemRotation".to_string(), Value::Float(self.rotation.get()));
        }
        update_block_entity(cx.session, &Value::Compound(tag), (x, y, z));
    }
}

fn send_block(cx: Cx, (x, y, z): (i32, i32, i32), definition_runtime_id: u32) {
    if !cx.session.shows_height(y) {
        return;
    }
    cx.session.send_packet(&UpdateBlockPacket {
        block_position_x: x,
        block_position_y: y,
        block_position_z: z,
        definition_runtime_id,
        flags: HashSet::from([UpdateBlockFlag::Priority, UpdateBlockFlag::Network, UpdateBlockFlag::Neighbors]),
        data_layer: 0,
    });
}
