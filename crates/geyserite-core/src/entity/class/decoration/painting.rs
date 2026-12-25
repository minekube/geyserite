//! Paintings
//!
//! Ported from: org/geysermc/geyser/entity/type/HangingEntity.java
//! Ported from: org/geysermc/geyser/entity/type/PaintingEntity.java

use bedrock_protocol_rs::packet::AddPaintingPacket;
use geyserite_protocol_java::packets::clientbound::{Direction, PaintingVariantHolder};

use super::super::{Cx, EntityClass, Field, Root};
use crate::entity::Vec3f;
use crate::level::PaintingType;
use crate::registry::java::JavaRegistries;

/// How far a painting is away from the middle of its block
const OFFSET: f32 = 0.46875;

#[derive(Default)]
pub struct HangingEntity {
    parent: Root,
}

impl EntityClass for HangingEntity {
    inherit!();
}

pub struct PaintingEntity {
    parent: HangingEntity,
    /// The id in the registry of the server
    variant: Field<Option<i32>>,
    direction: Field<Direction>,
}

impl Default for PaintingEntity {
    fn default() -> Self {
        // The server only sends another direction
        Self { parent: HangingEntity::default(), variant: Field::default(), direction: Field::new(Direction::South) }
    }
}

impl EntityClass for PaintingEntity {
    inherit!();

    fn spawn(&self, _cx: Cx) {
        // Java waits as well, as the metadata tells which painting it is
    }

    fn set_direction(&self, cx: Cx, direction: Direction) {
        self.direction.set(direction);
        self.update_painting(cx);
    }

    fn update_head_look_rotation(&self, _cx: Cx, _head_yaw: f32) {
        // Java ignores it too, as it would turn the painting
    }
}

impl PaintingEntity {
    pub fn set_painting_type(&self, cx: Cx, variant: PaintingVariantHolder) {
        // Bedrock can only show those from the registry
        if let PaintingVariantHolder::Id(id) = variant {
            self.variant.set(Some(id));
            self.update_painting(cx);
        }
    }

    fn update_painting(&self, cx: Cx) {
        let Some(variant) = self.variant.get() else {
            return;
        };
        cx.class().despawn(cx);
        let registries = cx.session.java_registries();
        let Some(painting) = registries.registry(JavaRegistries::PAINTING_VARIANT).get(variant).copied() else {
            return;
        };
        let direction = self.direction.get();
        let base = cx.base();
        cx.session.send_packet(&AddPaintingPacket::new(
            base.geyser_id() as i64,
            base.geyser_id(),
            bedrock_position(cx, painting, direction).into(),
            match direction {
                Direction::West => 1,
                Direction::North => 2,
                Direction::East => 3,
                _ => 0,
            },
            painting.bedrock_name(),
        ));
        base.set_valid(true);
        cx.session.camera_view().on_entity_respawned(cx.entity);
    }
}

fn bedrock_position(cx: Cx, painting: PaintingType, direction: Direction) -> Vec3f {
    let mut position = cx.base().position();
    // ViaVersion already does this for older servers
    if cx.session.emulate_post_1_18_logic() {
        position = position.add(Vec3f::new(0.5, 0.5, 0.5));
    }
    // The middle of an even number of blocks is between two of them, except for three
    let offset = |size: i32| if size > 1 && size != 3 { 0.5 } else { 0.0 };
    let (width, height) = painting.size();
    let (side, height) = (offset(width), offset(height));
    position.add(match direction {
        Direction::South => Vec3f::new(side, height, -OFFSET),
        Direction::West => Vec3f::new(OFFSET, height, side),
        Direction::North => Vec3f::new(-side, height, OFFSET),
        Direction::East => Vec3f::new(-OFFSET, height, -side),
        Direction::Up | Direction::Down => return position,
    })
}
