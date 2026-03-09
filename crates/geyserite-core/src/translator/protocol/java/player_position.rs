//! Java player position translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerPositionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerPositionTranslator.java
//!
//! Handles player position/teleport packets from the Java server.
//! This is critical for initial spawn positioning and teleportation.

use bedrock_protocol_rs::packet::{
        ChunkRadiusUpdatedPacket, MoveMode, MovePlayerPacket, RespawnPacket, RespawnState,
    SetEntityMotionPacket, TeleportationCause, };
    use bedrock_protocol_rs::types::Vector3f;

use geyserite_protocol_java::packets::clientbound::{ClientboundPlayerPositionPacket, PositionElement};

use crate::entity::{Entity, Vec3f};
use crate::session::{GeyserSession, TeleportCache};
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
        // Ported from: JavaPlayerPositionTranslator.acceptTeleport()
        // We need to send BOTH AcceptTeleportation AND MovePlayerPosRot packets.
        // Servers (especially ones like Hypixel) expect exact coordinates given back to them.
        // Without the position packet, the server won't know where to load chunks!
        tracing::debug!(
            "Accepting teleport id={} at position ({:.2}, {:.2}, {:.2})",
            teleport_id, x, y, z
        );
        session.send_teleport_acceptance(teleport_id, x, y, z, new_yaw, new_pitch);

        if !session.is_spawned() {
            // First spawn - initialize player position
            let entity_pos = Vec3f::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32);
            entity.base().set_position(entity_pos);
            entity.base().set_yaw(new_yaw);
            entity.base().set_pitch(new_pitch);
            entity.base().set_head_yaw(new_yaw);

            // Send RespawnPacket to signal server is ready
            let respawn_packet = RespawnPacket {
                position: Vector3f::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32),
                state: RespawnState::ServerReady,
                runtime_entity_id: 0, // Bedrock server behavior
            };
            session.send_packet(&respawn_packet);

            // Send SetEntityDataPacket with player entity metadata
            // Ported from: JavaPlayerPositionTranslator.java line 83 - entity.updateBedrockMetadata()
            // This is CRITICAL for the client to exit the loading screen. Without this,
            // the client stays stuck on loading because it doesn't receive player flags/metadata.
            session.send_player_entity_data();

            // Send MovePlayerPacket
            let move_packet = MovePlayerPacket {
                runtime_entity_id: entity.geyser_id(),
                position: Vector3f::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32),
                rotation: Vector3f::new(new_pitch, new_yaw, new_yaw), // pitch, yaw, head_yaw
                mode: MoveMode::Respawn,
                on_ground: false,
                riding_runtime_entity_id: 0,
                teleportation_cause: TeleportationCause::Unknown,
                entity_type: 0,
                tick: 0,
            };
            session.send_packet(&move_packet);

            // Fixes incorrect rotation upon login
            // Ported from: entity.updateOwnRotation() in JavaPlayerPositionTranslator.java line 95
            // Sends a second MovePlayerPacket (Teleport mode) + SetEntityMotionPacket
            let rotation_packet = MovePlayerPacket {
                runtime_entity_id: entity.geyser_id(),
                position: Vector3f::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32),
                rotation: Vector3f::new(new_pitch, new_yaw, new_yaw),
                mode: MoveMode::Teleport,
                on_ground: false,
                riding_runtime_entity_id: 0,
                teleportation_cause: TeleportationCause::Behavior,
                entity_type: 0,
                tick: 0,
            };
            session.send_packet(&rotation_packet);

            // Send motion packet so player doesn't lose velocity
            let motion_packet = SetEntityMotionPacket::new(
                entity.geyser_id(),
                Vector3f::new(0.0, 0.0, 0.0),
            );
            session.send_packet(&motion_packet);

            session.set_spawned(true);

            // Set TeleportCache to block movements until client reaches spawn position.
            // Ported from: Java line 100 — "Make sure the player moves away from (0, 32767, 0)
            // before accepting movement packets"
            // Uses entity.position() which is now at eye level after update above.
            let entity_pos_now = entity.position();
            session.set_unconfirmed_teleport(Some(TeleportCache::new(
                (entity_pos_now.x, entity_pos_now.y, entity_pos_now.z),
                (x, y, z),
                new_pitch,
                new_yaw,
                teleport_id,
            )));

            // Update chunk radius if needed
            let server_render_distance = session.server_render_distance();
            if server_render_distance > 32 {
                let chunk_radius_packet = ChunkRadiusUpdatedPacket::new(server_render_distance);
                session.send_packet(&chunk_radius_packet);
            }

            // Send NetworkChunkPublisherUpdatePacket to tell client where chunks will come from
            // This is critical for the client to receive and display chunks
            // Ported from: ChunkUtils.updateChunkPosition()
            use bedrock_protocol_rs::packet::NetworkChunkPublisherUpdatePacket;

            let render_radius = ((server_render_distance + 1) as f32 * std::f32::consts::SQRT_2).ceil() as u32;
            let chunk_publisher_packet = NetworkChunkPublisherUpdatePacket::at(
                x as i32, y as i32, z as i32,
                render_radius << 4, // Convert to block distance
            );
            session.send_packet(&chunk_publisher_packet);

            // Send empty chunks at player's actual position
            // Ported from: ChunkUtils.sendEmptyChunks() - radius 0 = just one chunk
            // This is critical - client needs at least one chunk at spawn position
            let chunk_x = (x as i32) >> 4;
            let chunk_z = (z as i32) >> 4;
            session.send_empty_chunk(chunk_x, chunk_z, false);

            tracing::info!(
                "Player spawned at position: x={:.2}, y={:.2}, z={:.2} (chunk {}, {})",
                x, y, z, chunk_x, chunk_z
            );

            // Send PlayerLoaded to Java server to signal we're ready for more chunks
            // Note: Java Geyser normally waits for SetLocalPlayerAsInitialized from Bedrock,
            // but we send it early to unblock chunk loading while Bedrock is still loading.
            session.send_player_loaded();

            return;
        }

        // Already spawned - this is a teleport
        // Ported from: JavaPlayerPositionTranslator.java lines 119-158
        tracing::debug!(
            "Teleport (id={}) to x={:.2}, y={:.2}, z={:.2}",
            teleport_id, x, y, z
        );

        // Get last position at feet level for trivial teleport check
        // Ported from: Java line 121 — entity.getPosition().down(EntityDefinitions.PLAYER.offset())
        let last_pos_feet = Vec3f::new(
            current_pos.x,
            current_pos.y - PLAYER_OFFSET,
            current_pos.z,
        );
        let last_pitch = entity.pitch();
        let last_yaw = entity.yaw();

        let teleport_dest = Vec3f::new(x as f32, y as f32, z as f32); // feet level

        // Move entity to new position (eye level)
        let entity_pos = Vec3f::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32);
        entity.base().set_position(entity_pos);
        entity.base().set_yaw(new_yaw);
        entity.base().set_pitch(new_pitch);

        // Send MovePlayerPacket for teleport (eye level)
        let move_packet = MovePlayerPacket {
            runtime_entity_id: entity.geyser_id(),
            position: Vector3f::new(x as f32, y as f32 + PLAYER_OFFSET, z as f32),
            rotation: Vector3f::new(new_pitch, new_yaw, new_yaw), // pitch, yaw, head_yaw
            mode: MoveMode::Teleport,
            on_ground: false,
            riding_runtime_entity_id: 0,
            teleportation_cause: TeleportationCause::Unknown,
            entity_type: 0,
            tick: 0,
        };
        session.send_packet(&move_packet);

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
            let motion_packet = SetEntityMotionPacket::with_tick(
                entity.geyser_id(),
                Vector3f::new(dx, dy, dz),
                0,
            );
            session.send_packet(&motion_packet);
        }

        // Trivial teleport optimization — ported from Java lines 152-156
        // Bedrock ignores teleports that are extremely close to the player's original
        // position and orientation, so skip the TeleportCache for trivial teleports.
        // This breaks re-teleport loops: when the server sends the same position again,
        // the cache is NOT created, so movements continue to flow without blocking.
        let dist_sq = (last_pos_feet.x - teleport_dest.x).powi(2)
            + (last_pos_feet.y - teleport_dest.y).powi(2)
            + (last_pos_feet.z - teleport_dest.z).powi(2);
        if dist_sq < 0.001 && (new_pitch - last_pitch).abs() < 5.0 && (new_yaw - last_yaw).abs() < 5.0 {
            tracing::debug!(
                "[TELEPORT] Trivial teleport id={} — dist²={:.6}, skipping TeleportCache",
                teleport_id, dist_sq
            );
            session.set_unconfirmed_teleport(None);
        } else {
            session.set_unconfirmed_teleport(Some(TeleportCache::new(
                (x as f32, y as f32 + PLAYER_OFFSET, z as f32),
                (x, y, z),
                new_pitch,
                new_yaw,
                teleport_id,
            )));
        }
    }
}
