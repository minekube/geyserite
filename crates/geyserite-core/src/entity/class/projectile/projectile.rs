//! Entities that keep flying without the server telling where they are
//!
//! Ported from: org/geysermc/geyser/entity/type/ProjectileEntity.java

use bedrock_protocol_rs::packet::{LevelEventPacket, MoveEntityDeltaFlag, MoveEntityDeltaPacket};
use geyserite_protocol_java::data::EntityType;

use super::super::{Cx, EntityClass, Field, Root, Rotation};
use crate::entity::{EntityFlag, Vec3f};
use crate::level::block::get_water_level;
use crate::origin::Shift;

/// `LevelEvent.PARTICLE_TELEPORT`
const PARTICLE_TELEPORT: i32 = 2013;

#[derive(Default)]
pub struct ProjectileEntity {
    parent: Root,
    /// Where Java saw it last. Movements are relative to this, and not to the simulated position.
    last_java_position: Field<Vec3f>,
    /// Where Bedrock was told it is. Not the same as the position on Bedrock before a movement, as
    /// the offset can change, or a fishing hook starts to float over lava.
    last_sent_position: Field<Option<Vec3f>>,
}

impl EntityClass for ProjectileEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        self.last_java_position.set(cx.base().position());
    }

    fn spawn(&self, cx: Cx) {
        self.parent.spawn(cx);
        self.last_sent_position.set(Some(cx.entity.bedrock_position()));
    }

    fn shift(&self, cx: Cx, by: Shift) {
        self.parent.shift(cx, by);
        self.last_java_position.set(by.vec(self.last_java_position.get()));
        // Different from every position, so that the next movement tells all axes
        self.last_sent_position.set(Some(Vec3f::new(f32::NAN, f32::NAN, f32::NAN)));
    }

    fn show_again(&self, cx: Cx) {
        let last_java_position = self.last_java_position.get();
        self.parent.show_again(cx);
        self.last_java_position.set(last_java_position);
    }

    fn tick(&self, cx: Cx) {
        if cx.removed_in_void() || cx.base().vehicle().is_some() {
            return;
        }
        let motion = cx.base().motion();
        cx.move_immediate(cx.base().position().add(motion), cx.base().is_on_ground());
        let (drag, gravity) = (cx.class().drag(cx), cx.class().gravity(cx));
        cx.class().set_motion(cx, motion.mul(drag).down(gravity));
    }

    fn move_absolute_immediate(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        let base = cx.base();
        base.set_on_ground(on_ground);
        let mut packet = MoveEntityDeltaPacket::new(base.geyser_id());
        packet.set_flag(MoveEntityDeltaFlag::OnGround, on_ground);
        packet.set_flag(MoveEntityDeltaFlag::Teleporting, teleported);
        // The snap is its own field since 26.40
        packet.force_move = teleported;

        let before = cx.entity.bedrock_position();
        base.set_position(position);
        let position = cx.entity.bedrock_position();
        let previous = self.last_sent_position.replace(Some(position)).unwrap_or(before);
        (packet.x, packet.y, packet.z) = (position.x, position.y, position.z);
        packet.set_flag(MoveEntityDeltaFlag::HasX, position.x != previous.x);
        packet.set_flag(MoveEntityDeltaFlag::HasY, position.y != previous.y);
        packet.set_flag(MoveEntityDeltaFlag::HasZ, position.z != previous.z);

        // Some classes ignore the rotation, so what is sent is what they made of it
        if rotation.yaw != base.yaw() {
            packet.set_flag(MoveEntityDeltaFlag::HasYaw, true);
            cx.class().set_yaw(cx, rotation.yaw);
        }
        if rotation.pitch != base.pitch() {
            packet.set_flag(MoveEntityDeltaFlag::HasPitch, true);
            cx.class().set_pitch(cx, rotation.pitch);
        }
        if rotation.head_yaw != base.head_yaw() {
            packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, true);
            cx.class().set_head_yaw(cx, rotation.head_yaw);
        }
        let rotation = cx.rotation();
        (packet.yaw, packet.pitch, packet.head_yaw) = (rotation.yaw, rotation.pitch, rotation.head_yaw);
        if packet.flags != 0 {
            cx.session.queue_packet_immediately(&packet);
        }
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        let position = self.last_java_position.get().add(delta);
        cx.class().move_absolute_immediate(cx, position, rotation, on_ground, false);
        self.last_java_position.set(cx.base().position());
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        cx.class().move_absolute_immediate(cx, position, rotation, on_ground, teleported);
        self.last_java_position.set(position);
    }

    fn gravity(&self, cx: Cx) -> f32 {
        if !cx.flag(EntityFlag::HasGravity) {
            return 0.0;
        }
        match cx.java_type() {
            EntityType::LingeringPotion | EntityType::SplashPotion => 0.05,
            EntityType::ExperienceBottle => 0.07,
            EntityType::Snowball | EntityType::Egg | EntityType::EnderPearl => 0.03,
            EntityType::LlamaSpit => 0.06,
            _ => 0.0,
        }
    }

    fn drag(&self, cx: Cx) -> f32 {
        if cx.class().is_in_water(cx) {
            return 0.8;
        }
        match cx.java_type() {
            EntityType::LingeringPotion
            | EntityType::SplashPotion
            | EntityType::ExperienceBottle
            | EntityType::Snowball
            | EntityType::Egg
            | EntityType::EnderPearl
            | EntityType::LlamaSpit => 0.99,
            EntityType::Fireball | EntityType::SmallFireball | EntityType::DragonFireball => 0.95,
            _ => 1.0,
        }
    }

    fn is_in_water(&self, cx: Cx) -> bool {
        get_water_level(cx.block_at(cx.base().position())).is_some()
    }

    fn despawn(&self, cx: Cx) {
        if cx.java_type() == EntityType::EnderPearl {
            cx.session.send_packet(&LevelEventPacket {
                event_type: PARTICLE_TELEPORT,
                position: cx.entity.bedrock_position().into(),
                data: 0,
            });
        }
        self.parent.despawn(cx);
    }
}

impl Cx<'_> {
    /// Moves the entity without changing where it looks.
    pub fn move_immediate(self, position: Vec3f, on_ground: bool) {
        self.class().move_absolute_immediate(self, position, self.rotation(), on_ground, false);
    }

    /// Removes the entity if it is 64 blocks below the world.
    pub fn removed_in_void(self) -> bool {
        let in_void = self.base().position().y < (self.session.dimension_min_y() - 64) as f32;
        if in_void {
            if let Some(entity) = self.entity_by_geyser_id(self.entity.geyser_id()) {
                self.session.remove_entity(&entity);
            }
        }
        in_void
    }
}
