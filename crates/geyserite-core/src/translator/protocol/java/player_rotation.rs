//! Java player rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerRotationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerRotationTranslator.java
//!
//! Handles player rotation updates from the Java server.
//! Updates the player entity's rotation on the Bedrock client.

use geyserite_protocol_java::packets::clientbound::ClientboundPlayerRotationPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java player rotation packets
///
/// Updates the session player's rotation (yaw, pitch, head yaw) when
/// the server sends a rotation update.
pub struct JavaPlayerRotationTranslator;

impl PacketTranslator<ClientboundPlayerRotationPacket> for JavaPlayerRotationTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerRotationPacket) {
        use bedrock_protocol_rs::packet::{MovePlayerPacket, MoveMode, TeleportationCause};
        use bedrock_protocol_rs::types::Vector3f;

        // y_rot is yaw (horizontal), x_rot is pitch (vertical)
        // Use y_rot for both yaw and head_yaw (they're the same for the session player)
        let player = session.player_entity();
        player.update_own_rotation(packet.y_rot, packet.x_rot, packet.y_rot);

        // Bedrock dismounts the local player when its head is rotated while riding.
        // Java's SessionPlayerEntity only updates its cached rotation in this case.
        if player.vehicle().is_some() {
            return;
        }

        // Get current position from entity
        let pos = player.base().position();

        // Send MovePlayerPacket to Bedrock client with rotation update
        let move_packet = MovePlayerPacket {
            runtime_entity_id: session.geyser_id(),
            position: Vector3f::new(pos.x, pos.y, pos.z),
            rotation: Vector3f::new(packet.x_rot, packet.y_rot, packet.y_rot), // pitch, yaw, head_yaw
            mode: MoveMode::Teleport,
            on_ground: player.base().is_on_ground(),
            riding_runtime_entity_id: player.vehicle().unwrap_or(0),
            teleportation_cause: TeleportationCause::Behavior,
            entity_type: 0,
            tick: 0, // Server doesn't provide tick, use 0
        };
        session.send_packet(&move_packet);
    }
}
