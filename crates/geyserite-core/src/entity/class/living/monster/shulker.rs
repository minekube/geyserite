//! Ported from: org/geysermc/geyser/entity/type/living/monster/ShulkerEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::clientbound::Direction;

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;
use crate::entity::EntityFlag;

/// The color of one that isn't dyed
const NO_COLOR: i32 = 16;

#[derive(Default)]
pub struct ShulkerEntity {
    parent: MonsterEntity,
}

impl EntityClass for ShulkerEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Java doesn't send the default color
        cx.put_int(entity_data_id::VARIANT, NO_COLOR);
        cx.set_flag(EntityFlag::Collidable, true);
        // A resource pack makes the invisible ones look right with these two
        cx.set_flag(EntityFlag::RenderWhenInvisible, true);
        cx.set_flag(EntityFlag::Bribed, true);
    }

    /// Java never moves it smoothly
    fn should_lerp(&self, _cx: Cx) -> bool {
        false
    }
}

impl ShulkerEntity {
    pub fn set_attached_face(&self, cx: Cx, face: Direction) {
        cx.put_byte(entity_data_id::SHULKER_ATTACH_FACE, face as i8);
    }

    /// How far it is open
    pub fn set_shulker_height(&self, cx: Cx, height: i8) {
        cx.put_int(entity_data_id::SHULKER_PEEK_AMOUNT, height.into());
    }

    pub fn set_shulker_color(&self, cx: Cx, color: i8) {
        let color = i32::from(color);
        // Bedrock counts the colors the other way around
        cx.put_int(entity_data_id::VARIANT, if color == NO_COLOR { NO_COLOR } else { (color - 15).abs() });
    }
}
