//! Entities that only differ a little from all others
//!
//! Ported from: org/geysermc/geyser/entity/type/EnderEyeEntity.java
//! Ported from: org/geysermc/geyser/entity/type/ExpOrbEntity.java
//! Ported from: org/geysermc/geyser/entity/type/FallingBlockEntity.java
//! Ported from: org/geysermc/geyser/entity/type/LeashKnotEntity.java
//! Ported from: org/geysermc/geyser/entity/type/LightningEntity.java
//! Ported from: org/geysermc/geyser/entity/type/OminousItemSpawnerEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;
use geyserite_protocol_java::packets::ItemStackJava;

use super::super::items::item_nbt;
use super::super::{Cx, EntityClass, Root};
use crate::entity::{EntityFlag, Vec3f};
use crate::util::InteractionResult;

#[derive(Default)]
pub struct EnderEyeEntity {
    parent: Root,
}

impl EntityClass for EnderEyeEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.put_float(entity_data_id::SCALE, 0.5);
    }
}

#[derive(Default)]
pub struct ExpOrbEntity {
    parent: Root,
}

impl EntityClass for ExpOrbEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // How much it is worth. Without any the client doesn't show the orb.
        cx.put_int(entity_data_id::TRADE_EXPERIENCE, 1);
    }
}

#[derive(Default)]
pub struct FallingBlockEntity {
    parent: Root,
}

impl EntityClass for FallingBlockEntity {
    inherit!();

    fn set_gravity(&self, cx: Cx, no_gravity: bool) {
        self.parent.set_gravity(cx, no_gravity);
        // Otherwise it still falls
        cx.set_flag(EntityFlag::NoAi, no_gravity);
    }
}

impl FallingBlockEntity {
    pub fn set_block(&self, cx: Cx, java_state: i32) {
        cx.put_int(entity_data_id::VARIANT, cx.session.bedrock_block_id(java_state) as i32);
    }
}

#[derive(Default)]
pub struct LeashKnotEntity {
    parent: Root,
}

impl EntityClass for LeashKnotEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Java sends the corner of the block
        cx.base().set_position(cx.base().position().add(Vec3f::new(0.5, 0.25, 0.5)));
    }

    fn interact(&self, _cx: Cx, _hand: Hand) -> InteractionResult {
        // Takes the leashes
        InteractionResult::Success
    }
}

#[derive(Default)]
pub struct LightningEntity {
    parent: Root,
}

impl EntityClass for LightningEntity {
    inherit!();

    fn spawn(&self, cx: Cx) {
        self.parent.spawn(cx);
        // Java clients play these by themselves
        cx.play_sound("ambient.weather.thunder", 10000.0, 0.8 + rand::random::<f32>() * 0.2);
        cx.play_sound("ambient.weather.lightning.impact", 2.0, 0.5 + rand::random::<f32>() * 0.2);
    }

    fn spawn_again(&self, cx: Cx) {
        self.parent.spawn(cx);
    }
}

#[derive(Default)]
pub struct OminousItemSpawnerEntity {
    parent: Root,
}

impl EntityClass for OminousItemSpawnerEntity {
    inherit!();
}

impl OminousItemSpawnerEntity {
    pub fn set_item(&self, cx: Cx, item: ItemStackJava) {
        // It is not only used for fireworks
        cx.put_nbt(entity_data_id::DISPLAY_FIREWORK, item_nbt(&cx.translate_item(&item)));
    }
}
