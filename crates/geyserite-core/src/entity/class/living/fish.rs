//! Fish and tadpoles
//!
//! Ported from: org/geysermc/geyser/entity/type/living/AbstractFishEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/WaterEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/TadpoleEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/PufferFishEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/TropicalFishEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass};
use super::MobEntity;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct AbstractFishEntity {
    parent: MobEntity,
}

impl EntityClass for AbstractFishEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.set_flag(EntityFlag::CanSwim, true);
        cx.set_flag(EntityFlag::Breathing, true);
        cx.set_flag(EntityFlag::CanClimb, false);
        cx.set_flag(EntityFlag::HasGravity, false);
    }

    /// On Java nobody can put a lead on it
    fn can_be_leashed(&self, _cx: Cx) -> bool {
        false
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if cx.is(item, "water_bucket") {
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

#[derive(Default)]
pub struct TadpoleEntity {
    parent: AbstractFishEntity,
}

impl EntityClass for TadpoleEntity {
    inherit!();

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if cx.is_in_tag(item, &ItemTag::FROG_FOOD) {
            InteractiveTag::Feed
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if cx.is_in_tag(item, &ItemTag::FROG_FOOD) {
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

#[derive(Default)]
pub struct PufferFishEntity {
    parent: AbstractFishEntity,
}

impl EntityClass for PufferFishEntity {
    inherit!();
}

impl PufferFishEntity {
    pub fn set_pufferfish_size(&self, cx: Cx, size: i32) {
        cx.put_byte(entity_data_id::PUFFED_STATE, size as i8);
        cx.put_int(entity_data_id::VARIANT, size);
    }
}

#[derive(Default)]
pub struct TropicalFishEntity {
    parent: AbstractFishEntity,
}

impl EntityClass for TropicalFishEntity {
    inherit!();
}

impl TropicalFishEntity {
    /// Java packs the shape, the pattern and both colors into one number, with a byte for each.
    pub fn set_fish_variant(&self, cx: Cx, variant: i32) {
        const SHAPES: i32 = 2;
        const PATTERNS: i32 = 6;
        const COLORS: i8 = 16;
        let [shape, pattern, base_color, pattern_color] = variant.to_le_bytes();
        let color = |color: u8| match color as i8 {
            color @ 0..COLORS => color,
            _ => 0,
        };
        cx.put_int(entity_data_id::VARIANT, i32::from(shape).min(SHAPES - 1));
        cx.put_int(entity_data_id::MARK_VARIANT, i32::from(pattern).min(PATTERNS - 1));
        cx.put_byte(entity_data_id::COLOR, color(base_color));
        cx.put_byte(entity_data_id::COLOR_2, color(pattern_color));
    }
}
