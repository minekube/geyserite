//! Ported from: org/geysermc/geyser/entity/type/living/monster/EnderDragonEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/monster/EnderDragonPartEntity.java

use std::f32::consts::TAU;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    AddEntityPacket, EntityEventType, MoveEntityAbsolutePacket, SimpleAttributeData, SpawnParticleEffectPacket,
};
use bedrock_protocol_rs::types::{entity_data_id, ParticleType};

use super::super::super::{Cx, EntityClass, Field, Root, Rotation};
use super::super::{LivingEntity, MobEntity};
use crate::entity::{vanilla_entities::ENDER_DRAGON_PART, Entity, EntityFlag, NetworkEntity, SpawnContext, Vec3f};
use crate::util::math::{direction, java_radians};

/// What the dragon does, in the ids of Java
mod phase {
    pub const LANDING: i32 = 3;
    pub const SITTING_FLAMING: i32 = 5;
    pub const SITTING_SCANNING: i32 = 6;
    pub const SITTING_ATTACKING: i32 = 7;
    pub const DYING: i32 = 9;
    pub const HOVERING: i32 = 10;
}

/// Width and height of the head, neck, body, the three parts of the tail, right wing and left wing.
/// In Java, their ids come right after the one of the dragon.
const PARTS: [(f32, f32); 8] =
    [(1.0, 1.0), (3.0, 3.0), (5.0, 3.0), (2.0, 2.0), (2.0, 2.0), (2.0, 2.0), (4.0, 2.0), (4.0, 2.0)];
const HEAD: usize = 0;

/// For how many ticks the dragon remembers where it was
const HISTORY: usize = 19;

/// Where the dragon was some ticks ago, to bend its neck and tail
#[derive(Clone, Copy, Default)]
struct Segment {
    yaw: f32,
    y: f32,
}

pub struct EnderDragonEntity {
    parent: MobEntity,
    /// The dragon can be hit on all of its parts, which are invisible entities.
    parts: Field<Vec<Arc<NetworkEntity>>>,
    /// The latest is the first
    history: Field<[Segment; HISTORY]>,
    phase: Field<i32>,
    phase_ticks: Field<i32>,
    ticks_till_growl: Field<i32>,
    wing_position: Field<f32>,
    last_wing_position: Field<f32>,
}

impl Default for EnderDragonEntity {
    fn default() -> Self {
        Self {
            parent: MobEntity::default(),
            parts: Field::default(),
            history: Field::default(),
            phase: Field::default(),
            phase_ticks: Field::default(),
            ticks_till_growl: Field::new(100),
            wing_position: Field::default(),
            last_wing_position: Field::default(),
        }
    }
}

impl EntityClass for EnderDragonEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.set_flag(EntityFlag::FireImmune, true);
    }

    fn is_enemy(&self, _cx: Cx) -> bool {
        true
    }

    /// Java never moves it smoothly
    fn should_lerp(&self, _cx: Cx) -> bool {
        false
    }

    fn set_health(&self, cx: Cx, health: f32) {
        self.parent.set_health(cx, health);
        if self.phase.get() == phase::DYING && self.health(cx) <= 0.0 {
            cx.play_entity_event(EntityEventType::EnderDragonDeath, 0);
        }
    }

    fn add_spawn_data(&self, cx: Cx, packet: &mut AddEntityPacket) {
        // A dragon that is dead once stays dead, so it must never be there without its health
        if let Some(living) = cx.class().find::<LivingEntity>() {
            let health = living.health_attribute();
            packet.attributes.push(SimpleAttributeData {
                name: health.name.to_string(),
                minimum: health.min,
                maximum: health.max,
                value: health.value,
            });
        }
    }

    fn spawn(&self, cx: Cx) {
        self.parent.spawn(cx);
        let parts: Vec<_> =
            (1..).zip(PARTS).map(|(id, size)| spawn_part(cx, cx.base().entity_id() + id, size)).collect();
        self.parts.set(parts);
        self.history.set([current_segment(cx); HISTORY]);
    }

    fn spawn_again(&self, cx: Cx) {
        // Its parts are entities of their own, and stay the same
        self.parent.spawn(cx);
    }

    fn despawn(&self, cx: Cx) {
        for part in self.parts.replace(Vec::new()) {
            let part: Arc<dyn Entity> = part;
            cx.session.remove_entity(&part);
        }
        self.parent.despawn(cx);
    }

    fn tick(&self, cx: Cx) {
        self.parent.tick(cx);
        self.tick_effects(cx);
        if !cx.flag(EntityFlag::NoAi) && cx.is_alive() {
            self.history.with(|history| {
                history.rotate_right(1);
                history[0] = current_segment(cx);
            });
            self.move_parts(cx);
        }
    }
}

impl EnderDragonEntity {
    pub fn set_phase(&self, cx: Cx, phase: i32) {
        self.phase.set(phase);
        self.phase_ticks.set(0);
        cx.set_flag(EntityFlag::Sitting, self.is_sitting());
    }

    fn is_sitting(&self) -> bool {
        matches!(self.phase.get(), phase::SITTING_FLAMING | phase::SITTING_SCANNING | phase::SITTING_ATTACKING)
    }

    fn is_flying(&self) -> bool {
        self.phase.get() != phase::HOVERING && !self.is_sitting()
    }

    fn move_parts(&self, cx: Cx) {
        let parts = self.parts.get();
        let position = cx.base().position();
        for (part, offset) in parts.iter().zip(self.part_offsets(cx.base().head_yaw())) {
            let part = Cx::new(cx.session, part.as_ref());
            part.class().move_absolute_raw(part, position.add(offset), Rotation::default(), false, false);
        }
    }

    /// Where the parts are, seen from the dragon
    fn part_offsets(&self, yaw: f32) -> [Vec3f; PARTS.len()] {
        let history = self.history.get();
        let base = history[5];
        // Neck and tail bend while the dragon flies up or down
        let pitch = f64::from(java_radians(10.0 * (base.y - history[10].y)));
        let (pitch_y, pitch_xz) = (pitch.sin() as f32, pitch.cos() as f32);
        // The head is lower while the dragon doesn't fly
        let head_duck = if self.is_flying() { base.y - history[0].y } else { -1.0 };

        let facing = direction(yaw);
        let in_front = |distance: f32| {
            Vec3f::new(facing.x * pitch_xz * distance, pitch_y * distance + head_duck, facing.z * -pitch_xz * distance)
        };
        let wing = direction(90.0 - yaw);
        let tail = |index: usize| {
            let distance = (index + 1) as f32 * 2.0;
            // It curls when the dragon turns
            let segment = history[12 + 2 * index];
            let along = direction(yaw + segment.yaw - base.yaw);
            Vec3f::new(
                -pitch_xz * (along.x * distance + facing.x * 1.5),
                segment.y - base.y - (distance + 1.5) * pitch_y + 1.5,
                pitch_xz * (along.z * distance + facing.z * 1.5),
            )
        };
        [
            in_front(6.5),
            in_front(5.5),
            Vec3f::new(facing.x * 0.5, 0.0, facing.z * -0.5),
            tail(0),
            tail(1),
            tail(2),
            Vec3f::new(wing.x * 4.5, 2.0, wing.z * 4.5),
            Vec3f::new(wing.x * -4.5, 2.0, wing.z * -4.5),
        ]
    }

    /// Java clients play these sounds and show the particles by themselves.
    fn tick_effects(&self, cx: Cx) {
        let wing_position = self.wing_position.get();
        if !cx.base().is_silent() {
            let height = |position: f32| (position * TAU).cos();
            if height(wing_position) <= -0.3 && height(self.last_wing_position.get()) >= -0.3 {
                cx.play_sound("mob.enderdragon.flap", 5.0, 0.8 + rand::random::<f32>() * 0.3);
            }
            if self.is_flying() {
                let ticks = self.ticks_till_growl.get();
                self.ticks_till_growl.set(ticks - 1);
                if ticks == 0 {
                    play_growl(cx);
                    self.ticks_till_growl.set(200 + (rand::random::<f32>() * 200.0) as i32);
                }
            }
            self.last_wing_position.set(wing_position);
        }
        if !cx.is_alive() {
            return;
        }

        self.wing_position.set(if cx.flag(EntityFlag::NoAi) {
            0.5
        } else if self.is_flying() {
            let motion = cx.base().motion();
            let speed = motion.distance_squared(Vec3f::zero()).sqrt();
            wing_position + 0.2 / (speed * 10.0 + 1.0) * motion.y.exp2()
        } else {
            wing_position + 0.1
        });

        let phase_ticks = self.phase_ticks.get() + 1;
        self.phase_ticks.set(phase_ticks);
        match self.phase.get() {
            phase::LANDING => {
                let Some(head) = self.parts.get().get(HEAD).cloned() else { return };
                let center = head.position().up(PARTS[HEAD].1 * 0.5);
                for _ in 0..8 {
                    cx.show_particle(ParticleType::DragonBreath, center.add(random_offset()), 0);
                }
            }
            phase::SITTING_FLAMING if phase_ticks % 2 == 0 && phase_ticks < 10 => {
                let Some(head) = self.parts.get().get(HEAD).cloned() else { return };
                // The event for it would show the particles in the middle of the dragon
                for _ in 0..8 {
                    cx.session.send_packet(&SpawnParticleEffectPacket::new(
                        cx.session.bedrock_dimension() as u8,
                        head.bedrock_position().add(random_offset()).into(),
                        "minecraft:dragon_breath_fire".to_string(),
                    ));
                }
            }
            phase::SITTING_ATTACKING => play_growl(cx),
            // It flies to the portal while it dies
            phase::DYING if phase_ticks % 10 == 0 => {
                let random = || rand::random::<f32>() - 0.5;
                let offset = Vec3f::new(8.0 * random(), 4.0 * random() + 2.0, 8.0 * random());
                cx.show_particle(ParticleType::Explode, cx.entity.bedrock_position().add(offset), 0);
            }
            _ => {}
        }
    }
}

fn current_segment(cx: Cx) -> Segment {
    Segment { yaw: cx.base().head_yaw(), y: cx.base().position().y }
}

/// Mostly less than half a block, with a normal distribution
fn random_offset() -> Vec3f {
    let gaussian = || (-2.0 * (1.0 - rand::random::<f32>()).ln()).sqrt() * (TAU * rand::random::<f32>()).cos();
    Vec3f::new(gaussian() / 2.0, gaussian() / 2.0, gaussian() / 2.0)
}

fn play_growl(cx: Cx) {
    cx.play_sound("mob.enderdragon.growl", 2.5, 0.8 + rand::random::<f32>() * 0.3);
}

fn spawn_part(cx: Cx, java_id: i32, (width, height): (f32, f32)) -> Arc<NetworkEntity> {
    let context = SpawnContext { java_id, ..SpawnContext::new(&ENDER_DRAGON_PART, Vec3f::zero()) };
    let entity = NetworkEntity::new(cx.session, context);
    let part = Cx::new(cx.session, entity.as_ref());
    part.put_float(entity_data_id::WIDTH, width);
    part.put_float(entity_data_id::HEIGHT, height);
    part.set_flag(EntityFlag::Invisible, true);
    part.set_flag(EntityFlag::FireImmune, true);
    let spawned: Arc<dyn Entity> = entity.clone();
    cx.session.spawn_entity(&spawned);
    entity
}

#[derive(Default)]
pub struct EnderDragonPartEntity {
    parent: Root,
}

impl EntityClass for EnderDragonPartEntity {
    inherit!();

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        let base = cx.base();
        base.set_position(position);
        base.set_rotation(rotation.yaw, rotation.pitch, rotation.head_yaw);
        base.set_on_ground(on_ground);
        if base.is_valid() {
            cx.session.queue_packet_immediately(&MoveEntityAbsolutePacket {
                runtime_entity_id: base.geyser_id(),
                position: cx.entity.bedrock_position().into(),
                rotation: base.bedrock_rotation().into(),
                on_ground,
                teleported,
                force_move: false,
                force_completion: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::types::EntityDataValue;
    use geyserite_protocol_java::data::EntityType;

    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{spawn, standing_player};

    /// Java says which part was hit with its id.
    #[tokio::test]
    async fn parts_have_the_ids_of_java() {
        const DRAGON: i32 = 20;
        let session = standing_player().await;
        let dragon = spawn(&session, DRAGON, EntityType::EnderDragon, (0.0, 70.0, 0.0));
        let cx = Cx::new(&session, dragon.as_ref());
        cx.class().tick(cx);

        let spawned = session.take_sent::<AddEntityPacket>();
        let part = |id: i32| {
            let part = session.entity_cache().read().get_entity_by_java_id(DRAGON + id).unwrap();
            let spawned = spawned.iter().find(|packet| packet.runtime_entity_id == part.geyser_id()).unwrap();
            let Some(EntityDataValue::Float(size)) = spawned.metadata.get(entity_data_id::WIDTH) else { panic!() };
            let position = part.position();
            let round = |value: f32| (value * 10.0).round() / 10.0;
            (*size, round(position.x), round(position.y), round(position.z))
        };
        let [head, neck, body, near_tail, tail, far_tail, right_wing, left_wing] =
            std::array::from_fn(|i| part(i as i32 + 1));
        assert_eq!([head, neck], [(1.0, 0.0, 70.0, -6.5), (3.0, 0.0, 70.0, -5.5)]);
        assert_eq!(body, (5.0, 0.0, 70.0, -0.5));
        assert_eq!(
            [near_tail, tail, far_tail].map(|(size, _, y, z)| (size, y, z)),
            [(2.0, 71.5, 3.5), (2.0, 71.5, 5.5), (2.0, 71.5, 7.5)]
        );
        assert_eq!([right_wing, left_wing], [(4.0, 4.5, 72.0, 0.0), (4.0, -4.5, 72.0, 0.0)]);
    }
}
