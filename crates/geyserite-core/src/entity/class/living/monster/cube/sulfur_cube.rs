//! A cube that behaves differently for every kind of block it swallows
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/cubemob/SulfurCubeEntity.java

use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket};
use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::super::{Cx, EntityClass, Field};
use super::AbstractCubeEntity;
use crate::entity::EquipmentSlot;
use crate::inventory::GeyserItemStack;
use crate::registry::java::JavaRegistries;
use crate::session::cache::tags::Tag;

pub const ARCHETYPE: &str = "sulfur_cube_archetype";
/// All but the first have an item tag of the same name. An item in more than one of them gets the first, so this is the
/// order that the hash map has in Java.
pub const ARCHETYPES: [&str; 13] = [
    "none",
    "bouncy",
    "light",
    "high_resistance",
    "hot",
    "slow_bouncy",
    "slow_flat",
    "fast_sliding",
    "sticky",
    "fast_flat",
    "regular",
    "slow_sliding",
    "explosive",
];

pub struct SulfurCubeEntity {
    parent: AbstractCubeEntity,
    fuse_ticks: Field<i32>,
    shown_fuse_ticks: Field<i32>,
}

impl Default for SulfurCubeEntity {
    fn default() -> Self {
        Self {
            parent: AbstractCubeEntity::default(),
            fuse_ticks: Field::new(-1),
            shown_fuse_ticks: Field::new(-1),
        }
    }
}

impl EntityClass for SulfurCubeEntity {
    inherit!();

    fn set_equipment(&self, cx: Cx, slot: EquipmentSlot, item: GeyserItemStack) {
        if slot != EquipmentSlot::Body {
            self.parent.set_equipment(cx, slot, item);
            return;
        }
        // The client shows what is in the hand as the block inside of the cube
        cx.send_main_hand(&item, 0);
        cx.session.send_packet(&LevelSoundEventPacket {
            sound: if item.is_empty() { sound_events::EJECT_BLOCK } else { sound_events::ABSORB_BLOCK },
            position: cx.entity.bedrock_position().into(),
            extra_data: -1,
            identifier: "minecraft:sulfur_cube".to_string(),
            entity_unique_id: cx.entity.geyser_id() as i64,
            ..Default::default()
        });
        cx.set_enum_property(ARCHETYPE, archetype(cx, &item));
        cx.update_bedrock_metadata();
    }

    // Java ignores the scale here as well, the size only depends on the age
    fn set_cube_scale(&self, _cx: Cx, _size: i32) {}

    fn baby_size(&self, _cx: Cx) -> f32 {
        1.0
    }

    fn tick(&self, cx: Cx) {
        self.parent.tick(cx);
        let ticks = self.fuse_ticks.with(|ticks| {
            *ticks -= i32::from(*ticks > 0);
            *ticks
        });
        if self.shown_fuse_ticks.replace(ticks) != ticks {
            cx.put_int(entity_data_id::FUSE_TIME, ticks);
            cx.update_bedrock_metadata();
        }
    }
}

impl SulfurCubeEntity {
    pub fn set_max_fuse(&self, cx: Cx, ticks: i32) {
        self.fuse_ticks.set(ticks);
        cx.put_int(entity_data_id::FUSE_TIME, ticks);
    }
}

fn archetype(cx: Cx, item: &GeyserItemStack) -> &'static str {
    if item.is_empty() {
        return "none";
    }
    let is_in_tag = |archetype: &&str| {
        let key = format!("minecraft:sulfur_cube_archetype/{archetype}").into();
        cx.is_in_tag(item, &Tag { registry: JavaRegistries::ITEM, key })
    };
    ARCHETYPES.into_iter().skip(1).find(is_in_tag).unwrap_or("regular")
}
