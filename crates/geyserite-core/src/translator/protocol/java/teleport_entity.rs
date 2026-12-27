//! Java teleport entity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/26.2/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java

use bedrock_protocol_rs::packet::SetEntityMotionPacket;
use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::packets::{ClientboundTeleportEntityPacket, PositionFlags};

use geyserite_protocol_java::packets::serverbound::ServerboundMovePlayerPosRotPacket;

use crate::entity::class::Rotation;
use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::math::{java_radians, x_y_rot};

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
        // What the server gets back has to be exactly what it said
        let (x, y, z) = (
            packet.x + if relatives.is_x_relative() { f64::from(current.x) } else { 0.0 },
            packet.y + if relatives.is_y_relative() { f64::from(current.y) } else { 0.0 },
            packet.z + if relatives.is_z_relative() { f64::from(current.z) } else { 0.0 },
        );
        let position = Vec3f::new(x as f32, y as f32, z as f32);
        let has_relative = relatives.is_x_relative() || relatives.is_y_relative() || relatives.is_z_relative();
        let interpolate =
            (entity.is_living_entity() || has_relative) && current.distance_squared(position) < 4096.0_f32 * 4096.0;
        let new_pitch =
            (packet.x_rot + if relatives.is_x_rot_relative() { entity.base().pitch() } else { 0.0 }).clamp(-90.0, 90.0);
        let new_yaw = packet.y_rot + if relatives.is_y_rot_relative() { entity.base().yaw() } else { 0.0 };
        let last_pitch = entity.base().pitch();
        let last_yaw = entity.base().yaw();

        let cx = entity.cx(session);
        let rotation = Rotation { yaw: new_yaw, pitch: new_pitch, head_yaw: new_yaw };
        if interpolate {
            let delta = position.sub(current);
            cx.class().move_relative(cx, delta, rotation, packet.on_ground);
            if has_relative && !session.should_simulate_vehicle(entity.geyser_id()) {
                // What the delta lost because it is rounded
                let ([from_x, from_y, from_z], [dx, dy, dz]) = (current.to_f64(), delta.to_f64());
                let rest = [x - from_x - dx, y - from_y - dy, z - from_z - dz];
                session.move_client_vehicle(cx.entity, rest);
            }
        } else {
            cx.class().move_absolute(cx, position, rotation, packet.on_ground, false);
        }
        // The Java Geyser forgets this, and the next tick brings a boat back to where it was
        if !interpolate || !has_relative && !session.should_simulate_vehicle(entity.geyser_id()) {
            session.sync_client_vehicle_position(cx.entity, [x, y, z]);
        }

        let mut motion = Vec3f::new(packet.delta_x as f32, packet.delta_y as f32, packet.delta_z as f32);
        let old_motion = entity.base().motion();
        if relatives.is_delta_x_relative() {
            motion.x += old_motion.x;
        }
        if relatives.is_delta_y_relative() {
            motion.y += old_motion.y;
        }
        if relatives.is_delta_z_relative() {
            motion.z += old_motion.z;
        }
        if relatives.is_rotate_delta() {
            motion = x_y_rot(motion, java_radians(last_pitch - new_pitch), java_radians(last_yaw - new_yaw));
        }
        cx.class().set_motion(cx, motion);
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
            session.send_vehicle_move(x, y, z, new_yaw, new_pitch, entity.base().is_on_ground());
        }
        if previously_removed_vehicle {
            session.send_java(ServerboundMovePlayerPosRotPacket::PACKET_ID, |buf| {
                ServerboundMovePlayerPosRotPacket::new(x, y, z, new_yaw, new_pitch, false, false).encode(buf);
            });
        }
    }
}

impl JavaTeleportEntityTranslator {
    pub fn new() -> Self {
        Self
    }
}
impl Default for JavaTeleportEntityTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use geyserite_protocol_java::data::EntityType;
    use geyserite_protocol_java::packets::clientbound::PositionElement;
    use geyserite_protocol_java::packets::serverbound::ServerboundMoveVehiclePacket;

    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{
        encoded, finish_movement, spawn, standing_player,
    };

    const ENTITY: i32 = 7;
    /// The client can not have this exactly, but the server has to get it back
    const FAR: f64 = 1_000_000.3;

    fn teleport(session: &GeyserSession, (x, y, z): (f64, f64, f64), relatives: u32) -> Vec<(i32, Bytes)> {
        let packet = ClientboundTeleportEntityPacket {
            id: ENTITY,
            x,
            y,
            z,
            delta_x: 0.5,
            delta_y: 0.0,
            delta_z: 0.0,
            y_rot: 90.0,
            x_rot: 0.0,
            relatives: relatives as i32,
            on_ground: true,
        };
        JavaTeleportEntityTranslator.translate(session, packet);
        std::mem::take(&mut *session.sent_java_packets.lock())
    }

    #[tokio::test]
    async fn entities_are_teleported() {
        let session = standing_player().await;
        let cow = spawn(&session, ENTITY, EntityType::Cow, (8.5, 64.0, 8.5));
        teleport(&session, (1.5, 70.0, 2.5), 0);
        finish_movement(&session, cow.as_ref());
        assert_eq!(cow.position(), Vec3f::new(1.5, 70.0, 2.5));
        assert_eq!((cow.base().yaw(), cow.base().motion()), (90.0, Vec3f::new(0.5, 0.0, 0.0)));

        teleport(&session, (1.0, 2.0, 1.0), PositionElement::Y.bit());
        finish_movement(&session, cow.as_ref());
        assert_eq!(cow.position(), Vec3f::new(1.0, 72.0, 1.0));
        assert_eq!(session.take_sent::<SetEntityMotionPacket>().len(), 2);
    }

    #[tokio::test]
    async fn the_server_hears_where_the_vehicle_of_the_player_went() {
        let session = standing_player().await;
        let minecart = spawn(&session, ENTITY, EntityType::Minecart, (8.5, 64.0, 8.5));
        assert_eq!(teleport(&session, (1.5, 70.0, 2.5), 0), []);
        minecart.base().set_passengers(vec![session.player_entity().geyser_id()]);
        let moved = encoded(|buf| {
            ServerboundMoveVehiclePacket::new(FAR, 71.0, 2.5, 90.0, 0.0, true).encode(buf);
        });
        let expected = [(ServerboundMoveVehiclePacket::PACKET_ID, moved)];
        assert_eq!(teleport(&session, (FAR, 71.0, 2.5), 0), expected);
    }

    #[tokio::test]
    async fn a_vehicle_that_is_gone_still_teleports_its_passenger() {
        let session = standing_player().await;
        session.player_entity().set_removed_player_vehicle_id(Some(ENTITY));
        let sent = teleport(&session, (FAR, 70.0, 2.5), 0);
        let expected = encoded(|buf| {
            ServerboundMovePlayerPosRotPacket::new(FAR, 70.0, 2.5, 90.0, 0.0, false, false).encode(buf);
        });
        assert_eq!(sent, [(ServerboundMovePlayerPosRotPacket::PACKET_ID, expected)]);
        assert_eq!(session.player_entity().position(), Vec3f::new(FAR as f32, 70.0, 2.5));
    }
}
