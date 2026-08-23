//! Java entity position sync translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaEntityPositionSyncTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaEntityPositionSyncTranslator.java
//!
//! This translator handles authoritative entity position synchronization.
//! It's used when the server wants to definitively set an entity's position.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundEntityPositionSyncPacket;

/// Translator for Java entity position sync packets
pub struct JavaEntityPositionSyncTranslator;

impl PacketTranslator<ClientboundEntityPositionSyncPacket> for JavaEntityPositionSyncTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundEntityPositionSyncPacket) {
        // Use session method to find entity (includes session player check)
        let entity = match session.get_entity_by_java_id(packet.id) {
            Some(e) => e,
            None => {
                tracing::trace!("EntityPositionSync for unknown entity {}", packet.id);
                return;
            }
        };

        // Skip teleport if player is controlling this entity as a vehicle
        // The client handles its own movement prediction when driving
        if session.should_simulate_vehicle(entity.geyser_id()) {
            tracing::trace!(
                "EntityPositionSync skipped - local VehicleComponent controls {}",
                entity.geyser_id()
            );
            return;
        }

        // Java: entity.teleport → entity.moveAbsolute (uses lerp for nearby living entities)
        let position = crate::entity::Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32);

        // Compute before the cached position is overwritten. Java clients snap rather than
        // interpolate a sync farther than 64 blocks (4096 = 64^2); Bedrock needs teleport
        // semantics there too, or a far sync gets lerped across the whole distance instead of
        // snapping, leaving the entity appearing to never really arrive.
        let teleported = entity.position().distance_squared(position) > 4096.0;

        session.sync_client_vehicle_position(entity.geyser_id(), position);

        entity.move_absolute(
            position,
            packet.yaw,
            packet.pitch,
            packet.yaw,
            packet.on_ground,
            teleported,
            session,
        );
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
