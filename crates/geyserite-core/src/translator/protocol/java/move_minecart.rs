//! Java move minecart translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveMinecartTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveMinecartTranslator.java
//!
//! Handles minecart movement with lerp steps.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// A lerp step for smooth minecart movement
#[derive(Debug, Clone)]
pub struct MinecartLerpStep {
    /// X position
    pub x: f64,
    /// Y position
    pub y: f64,
    /// Z position
    pub z: f64,
    /// Yaw rotation
    pub yaw: f32,
    /// Pitch rotation
    pub pitch: f32,
    /// Weight for interpolation
    pub weight: f32,
}

/// Java move minecart packet
#[derive(Debug, Clone)]
pub struct ClientboundMoveMinecartPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Lerp steps for smooth movement
    pub lerp_steps: Vec<MinecartLerpStep>,
}

/// Translator for Java move minecart packets
pub struct JavaMoveMinecartTranslator;

impl PacketTranslator<ClientboundMoveMinecartPacket> for JavaMoveMinecartTranslator {
    fn translate(&self, _session: &GeyserSession, packet: ClientboundMoveMinecartPacket) {
        if packet.lerp_steps.is_empty() {
            return;
        }

        // TODO: Get entity from cache
        // let entity = session.entity_cache().entity_by_java_id(packet.entity_id);
        // if let Some(minecart) = entity.as_minecart() {
        //     minecart.handle_minecart_move_packet(packet);
        // }

        tracing::trace!(
            "Minecart {} move with {} lerp steps",
            packet.entity_id,
            packet.lerp_steps.len()
        );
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
