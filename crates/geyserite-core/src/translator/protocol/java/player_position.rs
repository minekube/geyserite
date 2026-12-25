//! Where the Java server puts the player.
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerPositionTranslator.java

use bedrock_protocol_rs::packet::{
    ChunkRadiusUpdatedPacket, MoveMode, MovePlayerPacket, NetworkChunkPublisherUpdatePacket,
    RespawnPacket, RespawnState,
};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundPlayerPositionPacket, PositionElement,
};

use crate::entity::{Entity, Vec3f};
use crate::session::cache::teleport_cache::{TeleportCache, TeleportType};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::math::x_y_rot;

pub struct JavaPlayerPositionTranslator;

impl PacketTranslator<ClientboundPlayerPositionPacket> for JavaPlayerPositionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerPositionPacket) {
        if !session.is_logged_in() {
            return;
        }

        let player = session.player_entity();
        let old = player.position();
        // Java clients ignore it too in a vehicle
        if player.is_in_vehicle() {
            let position = (old.x as f64, old.y as f64, old.z as f64);
            session.accept_teleport(packet.id, position, player.java_yaw(), player.pitch());
            return;
        }

        let relatives = &packet.relatives;
        let from = |element, value: f32| if relatives.contains(element) { value } else { 0.0 };
        let position = (
            packet.position.x + from(PositionElement::X, old.x) as f64,
            packet.position.y + from(PositionElement::Y, old.y) as f64,
            packet.position.z + from(PositionElement::Z, old.z) as f64,
        );
        let relative = |is_relative, value: f32| if is_relative { value } else { 0.0 };
        let pitch = (packet.x_rot + relative(relatives.is_x_rot_relative(), player.pitch()))
            .clamp(-90.0, 90.0);
        let yaw = packet.y_rot + relative(relatives.is_y_rot_relative(), player.yaw());

        session.accept_teleport(packet.id, position, yaw, pitch);
        let destination = Vec3f::new(position.0 as f32, position.1 as f32, position.2 as f32);
        if !session.is_spawned() {
            spawn(session, &packet, destination);
            return;
        }

        let (old_yaw, old_pitch) = (player.yaw(), player.pitch());
        let motion = player.motion();
        let mut delta = Vec3f::new(
            packet.delta_movement.x as f32 + relative(relatives.is_delta_x_relative(), motion.x),
            packet.delta_movement.y as f32 + relative(relatives.is_delta_y_relative(), motion.y),
            packet.delta_movement.z as f32 + relative(relatives.is_delta_z_relative(), motion.z),
        );
        if relatives.is_rotate_delta() {
            delta =
                x_y_rot(delta, (old_pitch - pitch).to_radians(), (old_yaw - yaw).to_radians());
        }
        let keeps_velocity = delta.distance_squared(Vec3f::zero()) > 1.0e-8;
        let teleport_type =
            if keeps_velocity { TeleportType::KeepVelocity } else { TeleportType::Normal };

        // Has to be there first, the player is moved to the adjusted position of it
        session.set_unconfirmed_teleport(Some(TeleportCache::new(
            session,
            destination,
            delta,
            pitch,
            yaw,
            packet.id,
            teleport_type,
        )));
        player.move_absolute(session, destination, yaw, pitch, yaw, false, true);

        // Bedrock ignores teleports to almost the same place, so it would never confirm it
        if old.distance_squared(destination) < 0.001
            && (pitch - old_pitch).abs() < 5.0
            && (yaw - old_yaw).abs() < 5.0
        {
            session.set_unconfirmed_teleport(None);
        }

        // The teleport stopped the player
        if keeps_velocity {
            player.base().set_motion(delta);
            player.send_motion(session);
        }
    }
}

/// The first teleport puts the player into the world
fn spawn(session: &GeyserSession, packet: &ClientboundPlayerPositionPacket, position: Vec3f) {
    let player = session.player_entity();
    let (yaw, pitch) = (packet.y_rot, packet.x_rot);
    player.set_position(session, position);
    player.set_rotation(yaw, pitch, yaw);

    let bedrock_position: Vector3f = player.bedrock_position(session).into();
    session.send_packet(&RespawnPacket {
        position: bedrock_position,
        state: RespawnState::ServerReady,
        runtime_entity_id: 0,
    });
    // Without its flags the client stays on the loading screen
    session.send_player_entity_data();
    session.send_packet(&MovePlayerPacket {
        runtime_entity_id: player.geyser_id(),
        position: bedrock_position,
        rotation: player.base().bedrock_rotation().into(),
        mode: MoveMode::Respawn,
        ..Default::default()
    });
    // The client ignores the rotation above
    player.update_own_rotation(session, yaw, pitch, yaw);
    session.set_spawned(true);

    // The player has to leave (0, 32767, 0) before their movement counts
    session.set_unconfirmed_teleport(Some(TeleportCache::new(
        session,
        position,
        Vec3f::zero(),
        pitch,
        yaw,
        packet.id,
        TeleportType::Normal,
    )));

    let render_distance = session.server_render_distance();
    if render_distance > 32 {
        session.send_packet(&ChunkRadiusUpdatedPacket::new(render_distance));
    }

    // The client shows chunks only around this position
    let (x, y, z) =
        (position.x.floor() as i32, position.y.floor() as i32, position.z.floor() as i32);
    let radius = ((render_distance + 1) as f32 * std::f32::consts::SQRT_2).ceil() as u32;
    session.send_packet(&NetworkChunkPublisherUpdatePacket::at(x, y, z, radius << 4));
    // The client needs the chunk it's in to finish loading
    session.send_empty_chunk(x >> 4, z >> 4, false);
    // Java Geyser waits until the client is ready, but the client waits for chunks
    session.send_player_loaded();
}
