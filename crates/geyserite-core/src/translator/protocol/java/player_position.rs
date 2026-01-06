//! Java player position translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerPositionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerPositionTranslator.java
//!
//! Handles player position/teleport packets from the Java server.
//! This is critical for initial spawn positioning and teleportation.

use bedrockrs_proto::v786::enums::{PlayerPositionMode, PlayerRespawnState};
use bedrockrs_proto::v786::packets::{MovePlayerPacket, RespawnPacket, ChunkRadiusUpdatedPacket, SetActorMotionPacket};
use bedrockrs_proto::v786::GamePackets;
use bedrockrs_proto::v786::types::ActorRuntimeID as TypesActorRuntimeID;
use bedrockrs_shared::actor_runtime_id::ActorRuntimeID as SharedActorRuntimeID;
use vek::{Vec2, Vec3};

use geyserite_protocol_java::packets::clientbound::{ClientboundPlayerPositionPacket, PositionElement};

use crate::entity::{Entity, Vec3f};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Player offset in Bedrock (eyes above feet)
const PLAYER_OFFSET: f32 = 1.62;

/// Translates Java player position/teleport packets to Bedrock
pub struct JavaPlayerPositionTranslator;

impl PacketTranslator<ClientboundPlayerPositionPacket> for JavaPlayerPositionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerPositionPacket) {
        if !session.is_logged_in() {
            return;
        }

        let entity = session.player_entity();
        let current_pos = entity.position();

        // Calculate final position based on relative flags
        let mut x = packet.position.x;
        let mut y = packet.position.y;
        let mut z = packet.position.z;

        if packet.relatives.contains(PositionElement::X) {
            x += current_pos.x as f64;
        }
        if packet.relatives.contains(PositionElement::Y) {
            y += (current_pos.y - PLAYER_OFFSET) as f64;
        }
        if packet.relatives.contains(PositionElement::Z) {
            z += current_pos.z as f64;
        }

        // Calculate final rotation
        let mut new_pitch = packet.x_rot;
        let mut new_yaw = packet.y_rot;

        if packet.relatives.is_x_rot_relative() {
            new_pitch += entity.pitch();
        }
        if packet.relatives.is_y_rot_relative() {
            new_yaw += entity.yaw();
        }

        // Clamp pitch to valid range
        new_pitch = new_pitch.clamp(-90.0, 90.0);

        let teleport_id = packet.id;

        // Accept the teleport from Java server
        // TODO: Queue via event loop:
        // session.queue_downstream_action(|ds| async move {
        //     ds.send_accept_teleportation(teleport_id).await;
        //     ds.send_move_player_pos_rot(x, y, z, new_yaw, new_pitch).await;
        // });
        tracing::debug!(
            "Accepting teleport id={} at position ({:.2}, {:.2}, {:.2})",
            teleport_id, x, y, z
        );

        if !session.is_spawned() {
            // First spawn - initialize player position
            let entity_pos = Vec3f::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32);
            entity.base().set_position(entity_pos);
            entity.base().set_yaw(new_yaw);
            entity.base().set_pitch(new_pitch);
            entity.base().set_head_yaw(new_yaw);

            // Send RespawnPacket to signal server is ready
            let respawn_packet = RespawnPacket {
                position: Vec3::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32),
                state: PlayerRespawnState::ReadyToSpawn,
                player_runtime_id: TypesActorRuntimeID(0), // Bedrock server behavior
            };
            session.queue_upstream_packet(GamePackets::Respawn(respawn_packet));

            // Send MovePlayerPacket
            let move_packet = MovePlayerPacket {
                player_runtime_id: SharedActorRuntimeID(entity.geyser_id()),
                position: Vec3::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32),
                rotation: Vec2::new(new_pitch, new_yaw),
                y_head_rotation: new_yaw,
                position_mode: PlayerPositionMode::Respawn,
                on_ground: false,
                riding_runtime_id: SharedActorRuntimeID(0),
                tick: 0,
            };
            session.queue_upstream_packet(GamePackets::MovePlayer(move_packet));

            session.set_spawned(true);

            // Update chunk radius if needed
            let server_render_distance = session.server_render_distance();
            if server_render_distance > 32 {
                let chunk_radius_packet = ChunkRadiusUpdatedPacket {
                    chunk_radius: server_render_distance,
                };
                session.queue_upstream_packet(GamePackets::ChunkRadiusUpdated(chunk_radius_packet));
            }

            tracing::info!(
                "Player spawned at position: x={:.2}, y={:.2}, z={:.2}",
                x, y, z
            );
            return;
        }

        // Already spawned - this is a teleport
        tracing::debug!(
            "Teleport (id={}) to x={:.2}, y={:.2}, z={:.2}",
            teleport_id, x, y, z
        );

        // Move entity to new position
        let entity_pos = Vec3f::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32);
        entity.base().set_position(entity_pos);
        entity.base().set_yaw(new_yaw);
        entity.base().set_pitch(new_pitch);

        // Send MovePlayerPacket for teleport
        let move_packet = MovePlayerPacket {
            player_runtime_id: SharedActorRuntimeID(entity.geyser_id()),
            position: Vec3::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32),
            rotation: Vec2::new(new_pitch, new_yaw),
            y_head_rotation: new_yaw,
            position_mode: PlayerPositionMode::Teleport {
                teleportation_cause: 0,
                source_actor_type: 0,
            },
            on_ground: false,
            riding_runtime_id: SharedActorRuntimeID(0),
            tick: 0,
        };
        session.queue_upstream_packet(GamePackets::MovePlayer(move_packet));

        // Handle delta movement (velocity) if present
        let delta = &packet.delta_movement;
        let has_velocity = delta.x.abs() > 1e-8 || delta.y.abs() > 1e-8 || delta.z.abs() > 1e-8;

        if has_velocity {
            let mut dx = delta.x as f32;
            let mut dy = delta.y as f32;
            let mut dz = delta.z as f32;

            if packet.relatives.is_delta_x_relative() {
                dx += entity.motion().x;
            }
            if packet.relatives.is_delta_y_relative() {
                dy += entity.motion().y;
            }
            if packet.relatives.is_delta_z_relative() {
                dz += entity.motion().z;
            }

            entity.base().set_motion(Vec3f::new(dx, dy, dz));

            // Send motion packet
            let motion_packet = SetActorMotionPacket {
                target_runtime_id: TypesActorRuntimeID(entity.geyser_id()),
                motion: Vec3::new(dx, dy, dz),
                server_tick: 0,
            };
            session.queue_upstream_packet(GamePackets::SetActorMotion(motion_packet));
        }
    }
}
