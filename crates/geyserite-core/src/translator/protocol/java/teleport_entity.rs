//! Java teleport entity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/26.2/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java

use bedrock_protocol_rs::packet::SetEntityMotionPacket;
use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::packets::{ClientboundTeleportEntityPacket, PositionFlags};

use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaTeleportEntityTranslator;

impl PacketTranslator<ClientboundTeleportEntityPacket> for JavaTeleportEntityTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTeleportEntityPacket) {
        let previously_removed_vehicle = session.get_entity_by_java_id(packet.id).is_none()
            && session.player_entity().removed_player_vehicle_id() == Some(packet.id);
        let entity = if previously_removed_vehicle {
            crate::session::EntityRef::SessionPlayer(session.player_entity())
        } else {
            match session.get_entity_by_java_id(packet.id) {
                Some(entity) => entity,
                None => return,
            }
        };

        let relatives = PositionFlags::new(packet.relatives as u32);
        let current = entity.position();
        let position = Vec3f::new(
            packet.x as f32 + if relatives.is_x_relative() { current.x } else { 0.0 },
            packet.y as f32 + if relatives.is_y_relative() { current.y } else { 0.0 },
            packet.z as f32 + if relatives.is_z_relative() { current.z } else { 0.0 },
        );
        let has_relative = relatives.is_x_relative() || relatives.is_y_relative() || relatives.is_z_relative();
        let interpolate = (entity.is_living_entity() || has_relative)
            && current.distance_squared(position) < 4096.0_f32 * 4096.0;
        let new_pitch = (packet.x_rot + if relatives.is_x_rot_relative() { entity.pitch() } else { 0.0 })
            .clamp(-90.0, 90.0);
        let new_yaw = packet.y_rot + if relatives.is_y_rot_relative() { entity.yaw() } else { 0.0 };
        let last_pitch = entity.pitch();
        let last_yaw = entity.yaw();

        if interpolate {
            entity.move_relative(
                (position.x - current.x) as f64,
                (position.y - current.y) as f64,
                (position.z - current.z) as f64,
                new_yaw,
                new_pitch,
                new_yaw,
                packet.on_ground,
                session,
            );
        } else {
            entity.teleport(session, position.to_vek(), new_yaw, new_pitch, packet.on_ground);
        }

        let mut motion = Vec3f::new(packet.delta_x as f32, packet.delta_y as f32, packet.delta_z as f32);
        let old_motion = entity.motion();
        if relatives.is_delta_x_relative() { motion.x += old_motion.x; }
        if relatives.is_delta_y_relative() { motion.y += old_motion.y; }
        if relatives.is_delta_z_relative() { motion.z += old_motion.z; }
        if relatives.is_rotate_delta() {
            motion = rotate_delta(motion, (last_pitch - new_pitch).to_radians(), (last_yaw - new_yaw).to_radians());
        }
        entity.set_motion(motion);
        if motion.distance_squared(Vec3f::zero()) > 1.0e-8 {
            session.send_packet(&SetEntityMotionPacket {
                runtime_entity_id: entity.geyser_id(),
                motion: Vector3f::new(motion.x, motion.y, motion.z),
                tick: 0,
            });
        }

        if !interpolate
            && !previously_removed_vehicle
            && entity.base().passengers().first() == Some(&session.player_entity().geyser_id())
        {
            session.send_vehicle_move(position.x as f64, position.y as f64, position.z as f64, new_yaw, new_pitch, entity.is_on_ground());
        }
        if previously_removed_vehicle {
            session.send_position_rotation(position.x as f64, position.y as f64, position.z as f64, new_yaw, new_pitch, false);
        }
    }
}

/// Ported from `MathUtils.xYRot`.
fn rotate_delta(vector: Vec3f, pitch: f32, yaw: f32) -> Vec3f {
    let (sin_yaw, cos_yaw) = yaw.sin_cos();
    let x = vector.x * cos_yaw - vector.z * sin_yaw;
    let z = vector.x * sin_yaw + vector.z * cos_yaw;
    let (sin_pitch, cos_pitch) = pitch.sin_cos();
    Vec3f::new(x, vector.y * cos_pitch - z * sin_pitch, vector.y * sin_pitch + z * cos_pitch)
}

impl JavaTeleportEntityTranslator { pub fn new() -> Self { Self } }
impl Default for JavaTeleportEntityTranslator { fn default() -> Self { Self::new() } }
