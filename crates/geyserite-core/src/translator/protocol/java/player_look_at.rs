//! Java player look at translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerLookAtTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerLookAtTranslator.java
//!
//! Makes the player look at a specific position or entity.

use bedrockrs_proto::v786::enums::PlayerPositionMode;
use bedrockrs_proto::v786::packets::MovePlayerPacket;
use bedrockrs_proto::v786::GamePackets;
use bedrockrs_shared::actor_runtime_id::ActorRuntimeID;
use geyserite_protocol_java::packets::{ClientboundPlayerLookAtPacket, RotationOrigin};
use vek::{Vec2, Vec3};

use crate::entity::base::Entity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::wrap_degrees;

/// Translates Java player look at packets
///
/// Calculates the rotation needed to look at a target position.
pub struct JavaPlayerLookAtTranslator;

impl PacketTranslator<ClientboundPlayerLookAtPacket> for JavaPlayerLookAtTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerLookAtPacket) {
        let target_position = target_position(session, &packet);
        let player = session.player_entity();
        let self_position = player.position();

        let x_delta = target_position.0 - self_position.x as f64;
        let y_delta = target_position.1 - self_position.y as f64;
        let z_delta = target_position.2 - self_position.z as f64;
        let sqrt = (x_delta * x_delta + z_delta * z_delta).sqrt();

        let pitch = wrap_degrees(-y_delta.atan2(sqrt).to_degrees()) as f32;
        let yaw = wrap_degrees(z_delta.atan2(x_delta).to_degrees() - 90.0) as f32;

        // Update player's rotation (head_yaw is also set to yaw in this packet)
        player.update_own_rotation(yaw, pitch, yaw);

        // Send MovePlayerPacket to Bedrock client with rotation update
        let move_packet = MovePlayerPacket {
            player_runtime_id: ActorRuntimeID(session.geyser_id()),
            position: Vec3::new(self_position.x, self_position.y, self_position.z),
            rotation: Vec2::new(pitch, yaw),
            y_head_rotation: yaw,
            position_mode: PlayerPositionMode::Normal,
            on_ground: player.base().is_on_ground(),
            riding_runtime_id: ActorRuntimeID(player.vehicle().unwrap_or(0)),
            tick: 0,
        };
        session.queue_upstream_packet(GamePackets::MovePlayer(move_packet));

        tracing::debug!(
            "[PlayerLookAt] Looking at ({:.2}, {:.2}, {:.2}) -> yaw={:.1} pitch={:.1}",
            target_position.0,
            target_position.1,
            target_position.2,
            yaw,
            pitch
        );
    }
}

/// Calculate the target position to look at
fn target_position(session: &GeyserSession, packet: &ClientboundPlayerLookAtPacket) -> (f64, f64, f64) {
    if let Some(entity_origin) = packet.target_entity_origin {
        if let Some(entity_id) = packet.target_entity_id {
            if let Some(target) = session.entity_cache().read().get_entity_by_java_id(entity_id) {
                let pos = target.position();
                return match entity_origin {
                    RotationOrigin::Feet => (pos.x as f64, pos.y as f64, pos.z as f64),
                    RotationOrigin::Eyes => {
                        // Add bounding box height for eyes position
                        // TODO: Get actual bounding box height from entity definition
                        let eye_height = 1.62; // Default player eye height
                        (pos.x as f64, pos.y as f64 + eye_height, pos.z as f64)
                    }
                };
            }
        }
    }
    (packet.x, packet.y, packet.z)
}
