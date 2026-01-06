//! Java player rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerRotationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerRotationTranslator.java
//!
//! Handles player rotation updates from the Java server.
//! Updates the player entity's rotation on the Bedrock client.

use bedrockrs_proto::v786::enums::PlayerPositionMode;
use bedrockrs_proto::v786::packets::MovePlayerPacket;
use bedrockrs_proto::v786::GamePackets;
use bedrockrs_shared::actor_runtime_id::ActorRuntimeID;
use geyserite_protocol_java::packets::clientbound::ClientboundPlayerRotationPacket;
use vek::{Vec2, Vec3};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java player rotation packets
///
/// Updates the session player's rotation (yaw, pitch, head yaw) when
/// the server sends a rotation update.
pub struct JavaPlayerRotationTranslator;

impl PacketTranslator<ClientboundPlayerRotationPacket> for JavaPlayerRotationTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerRotationPacket) {
        // y_rot is yaw (horizontal), x_rot is pitch (vertical)
        // Use y_rot for both yaw and head_yaw (they're the same for the session player)
        let player = session.player_entity();
        player.update_own_rotation(packet.y_rot, packet.x_rot, packet.y_rot);

        // Get current position from entity
        let pos = player.base().position();

        // Send MovePlayerPacket to Bedrock client with rotation update
        let move_packet = MovePlayerPacket {
            player_runtime_id: ActorRuntimeID(session.geyser_id()),
            position: Vec3::new(pos.x, pos.y, pos.z),
            rotation: Vec2::new(packet.x_rot, packet.y_rot), // pitch, yaw
            y_head_rotation: packet.y_rot,
            position_mode: PlayerPositionMode::Normal,
            on_ground: player.base().is_on_ground(),
            riding_runtime_id: ActorRuntimeID(player.vehicle().unwrap_or(0)),
            tick: 0, // Server doesn't provide tick, use 0
        };
        session.queue_upstream_packet(GamePackets::MovePlayer(move_packet));
    }
}
