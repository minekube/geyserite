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

/// How far a painting is away from one side of its block, and from the other
const NEAR: f32 = 1.0 / 32.0;
const FAR: f32 = 31.0 / 32.0;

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
    /// Whether the server said which painting it is, or didn't in time
    is_decided: Field<bool>,
    direction: Field<Direction>,
}

impl Default for PaintingEntity {
    fn default() -> Self {
        // The server only sends another direction
        Self {
            parent: HangingEntity::default(),
            variant: Field::default(),
            is_decided: Field::default(),
            direction: Field::new(Direction::South),
        }
    }
}

impl EntityClass for PaintingEntity {
    inherit!();

    fn spawn(&self, _cx: Cx) {
        // Java waits as well, as the metadata tells which painting it is
    }

    /// The server doesn't send the first painting of the registry, as that is the default. Geyser waits
    /// for it forever, so its players never see the painting "alban". On purpose ours shows it.
    fn draw_tick(&self, cx: Cx) {
        if !self.is_decided.replace(true) {
            self.variant.set(Some(0));
            self.update_painting(cx);
        }
    }

    fn show_again(&self, cx: Cx) {
        // The client can't move it
        self.update_painting(cx);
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
        self.is_decided.set(true);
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
    // ViaVersion already adds this for older servers
    if !cx.session.emulate_post_1_18_logic() {
        position = position.sub(Vec3f::new(0.5, 0.5, 0.5));
    }
    // The middle of an even number of blocks is between two of them
    let (width, height) = painting.size();
    let (right, left) = if width % 2 == 0 { (1.0, 0.0) } else { (0.5, 0.5) };
    let height = if height % 2 == 0 { 1.0 } else { 0.5 };
    position.add(match direction {
        Direction::South => Vec3f::new(right, height, NEAR),
        Direction::West => Vec3f::new(FAR, height, right),
        Direction::North => Vec3f::new(left, height, FAR),
        Direction::East => Vec3f::new(NEAR, height, left),
        Direction::Up | Direction::Down => return position,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::{Entity, JavaEntityType, NetworkEntity, SpawnContext, ENTITY_DEFINITIONS};
    use crate::session::GeyserSession;
    use std::sync::Arc;

    /// The pictures the client gets after the painting appeared, and after the next tick
    async fn shown(variant: Option<PaintingVariantHolder>) -> [Vec<String>; 2] {
        let session = GeyserSession::for_test().await;
        let variants: &[_] = &[("alban", None), ("pond", None)];
        session.java_registry_cache().set_for_test(&[(JavaRegistries::PAINTING_VARIANT.name, variants)]);
        let context = SpawnContext::new(ENTITY_DEFINITIONS.get(JavaEntityType::Painting).unwrap(), Vec3f::zero());
        let entity: Arc<dyn Entity> = NetworkEntity::new(&session, context);
        session.spawn_entity(&entity);
        let cx = Cx::new(&session, entity.as_ref());
        if let Some(variant) = variant {
            cx.class().find::<PaintingEntity>().unwrap().set_painting_type(cx, variant);
        }
        let motives = || session.take_sent::<AddPaintingPacket>().into_iter().map(|it| it.motive).collect();
        let at_once = motives();
        session.tick();
        session.tick();
        [at_once, motives()]
    }

    #[tokio::test]
    async fn a_painting_is_the_first_one_if_the_server_does_not_say_which() {
        assert_eq!(shown(None).await, [vec![], vec!["Alban".to_string()]]);
        assert_eq!(shown(Some(PaintingVariantHolder::Id(1))).await, [vec!["pond".to_string()], vec![]]);
        // One that Bedrock can't show stays away
        let own =
            PaintingVariantHolder::Custom { width: 1, height: 1, asset_id: "own".into(), title: None, author: None };
        assert_eq!(shown(Some(own)).await, [Vec::<String>::new(), vec![]]);
    }

    #[tokio::test]
    async fn paintings_are_in_front_of_their_wall() {
        let session = GeyserSession::for_test().await;
        let context = SpawnContext::new(ENTITY_DEFINITIONS.get(JavaEntityType::Painting).unwrap(), Vec3f::zero());
        let entity = NetworkEntity::new(&session, context);
        // Newer servers send the corner of the block, older ones the middle
        let corner = if session.emulate_post_1_18_logic() { 0.0 } else { 0.5 };
        entity.base().set_position(Vec3f::new(8.0 + corner, 64.0 + corner, -3.0 + corner));
        let cx = Cx::new(&session, entity.as_ref());
        let offset = |painting, direction| bedrock_position(cx, painting, direction).sub(Vec3f::new(8.0, 64.0, -3.0));

        let small = PaintingType::Kebab;
        assert_eq!(offset(small, Direction::South), Vec3f::new(0.5, 0.5, NEAR));
        assert_eq!(offset(small, Direction::East), Vec3f::new(NEAR, 0.5, 0.5));
        assert_eq!(offset(small, Direction::North), Vec3f::new(0.5, 0.5, FAR));
        assert_eq!(offset(small, Direction::West), Vec3f::new(FAR, 0.5, 0.5));
        // 4 x 3 blocks
        let big = PaintingType::Skeleton;
        assert_eq!(offset(big, Direction::South), Vec3f::new(1.0, 0.5, NEAR));
        assert_eq!(offset(big, Direction::East), Vec3f::new(NEAR, 0.5, 0.0));
        assert_eq!(offset(big, Direction::North), Vec3f::new(0.0, 0.5, FAR));
        assert_eq!(offset(big, Direction::West), Vec3f::new(FAR, 0.5, 1.0));
    }
}
