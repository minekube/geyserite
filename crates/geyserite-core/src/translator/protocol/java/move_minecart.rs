//! Java move minecart translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveMinecartTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveMinecartTranslator.java
//!
//! Handles minecart movement with lerp steps. The MinecartEntity stores these steps
//! and processes them through its Tickable::tick() implementation for smooth interpolation.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::{ClientboundMoveMinecartPacket, MinecartStep};

/// Translator for Java move minecart packets
pub struct JavaMoveMinecartTranslator;

impl PacketTranslator<ClientboundMoveMinecartPacket> for JavaMoveMinecartTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveMinecartPacket) {
        if packet.lerp_steps.is_empty() {
            return;
        }

        // Get the entity from cache
        let entity_cache = session.entity_cache().read();
        let entity = match entity_cache.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!(
                    "Received minecart move for unknown entity {}",
                    packet.entity_id
                );
                return;
            }
        };

        // For smooth interpolation, MinecartEntity stores lerp steps and processes
        // them through its Tickable::tick() implementation over multiple ticks.
        // When entity ticking is enabled, call minecart.handle_minecart_move_packet(steps)
        // to queue the steps for smooth interpolation.
        //
        // Current behavior: Send immediate position update to last step position.
        // Full smooth interpolation requires calling MinecartEntity::handle_minecart_move_packet()
        // and then invoking tick() each game tick via the session's entity tick loop.
        if let Some(last_step) = packet.lerp_steps.last() {
            let geyser_id = entity.geyser_id();
            drop(entity_cache);

            // Send position update to Bedrock
            use bedrock_protocol_rs::packet::MoveEntityAbsolutePacket;

            let move_packet = MoveEntityAbsolutePacket {
                runtime_entity_id: geyser_id,
                position: bedrock_protocol_rs::types::Vector3f::new(
                    last_step.x as f32,
                    last_step.y as f32,
                    last_step.z as f32,
                ),
                rotation: bedrock_protocol_rs::types::Vector3f::new(
                    last_step.x_rot,
                    last_step.y_rot,
                    0.0, // head yaw
                ),
                on_ground: true,
                teleported: false, // Not a teleport, smooth movement
                force_move: false,
                force_completion: false,
            };

            session.send_packet(&move_packet);

            tracing::trace!(
                "Minecart {} moved to ({:.2}, {:.2}, {:.2}) with {} lerp steps",
                packet.entity_id,
                last_step.x,
                last_step.y,
                last_step.z,
                packet.lerp_steps.len()
            );
        }
    }
}

impl JavaMoveMinecartTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaMoveMinecartTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundMoveMinecartPacket {
            entity_id: 1,
            lerp_steps: vec![],
        };
        assert!(packet.lerp_steps.is_empty());
    }
}
