//! Java entity position sync translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaEntityPositionSyncTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaEntityPositionSyncTranslator.java
//!
//! This translator handles authoritative entity position synchronization.
//! It's used when the server wants to definitively set an entity's position.

use crate::entity::class::Rotation;
use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundEntityPositionSyncPacket;

/// Translator for Java entity position sync packets
pub struct JavaEntityPositionSyncTranslator;

impl PacketTranslator<ClientboundEntityPositionSyncPacket> for JavaEntityPositionSyncTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundEntityPositionSyncPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.id) else { return };
        // The client moves the vehicle it controls by itself
        if session.should_simulate_vehicle(entity.geyser_id()) {
            return;
        }
        let position = Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
        // Java clients don't move the entity smoothly either if it's further away
        let teleported = entity.position().distance_squared(position) > 64.0 * 64.0;
        session.sync_client_vehicle_position(entity.geyser_id(), position);

        // The head looks where the body does
        let rotation = Rotation { yaw: packet.yaw, pitch: packet.pitch, head_yaw: packet.yaw };
        let cx = entity.cx(session);
        cx.class().move_absolute(cx, position, rotation, packet.on_ground, teleported);
    }
}

impl JavaEntityPositionSyncTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaEntityPositionSyncTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundEntityPositionSyncPacket {
            id: 123,
            x: 100.0,
            y: 64.0,
            z: 200.0,
            velocity_x: 0.0,
            velocity_y: 0.0,
            velocity_z: 0.0,
            yaw: 45.0,
            pitch: 0.0,
            on_ground: true,
        };

        assert_eq!(packet.id, 123);
        assert_eq!(packet.x, 100.0);
        assert!(packet.on_ground);
    }
}
