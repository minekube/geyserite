//! Java entity position sync translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaEntityPositionSyncTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaEntityPositionSyncTranslator.java
//!
//! This translator handles authoritative entity position synchronization.
//! It's used when the server wants to definitively set an entity's position.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java entity position sync packet
///
/// Used for authoritative position synchronization, typically for vehicles
/// or when the server needs to correct entity positions.
#[derive(Debug, Clone)]
pub struct ClientboundEntityPositionSyncPacket {
    /// The entity ID
    pub id: i32,
    /// X position
    pub x: f64,
    /// Y position
    pub y: f64,
    /// Z position
    pub z: f64,
    /// Velocity X
    pub velocity_x: f64,
    /// Velocity Y
    pub velocity_y: f64,
    /// Velocity Z
    pub velocity_z: f64,
    /// Yaw rotation
    pub yaw: f32,
    /// Pitch rotation
    pub pitch: f32,
    /// Whether the entity is on ground
    pub on_ground: bool,
}

/// Translator for Java entity position sync packets
pub struct JavaEntityPositionSyncTranslator;

impl PacketTranslator<ClientboundEntityPositionSyncPacket> for JavaEntityPositionSyncTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundEntityPositionSyncPacket) {
        // Get the entity
        let entity = {
            let cache = session.entity_cache().read();
            cache.get_entity_by_java_id(packet.id)
        };

        let entity = match entity {
            Some(e) => e,
            None => {
                tracing::trace!("EntityPositionSync for unknown entity {}", packet.id);
                return;
            }
        };

        // Skip teleport if player is controlling this entity as a vehicle
        // The client handles its own movement prediction when driving
        if let Some(vehicle_id) = session.player_entity().vehicle() {
            if vehicle_id == entity.geyser_id() {
                tracing::trace!(
                    "EntityPositionSync skipped - player is controlling vehicle {}",
                    entity.geyser_id()
                );
                return;
            }
        }

        // Teleport the entity to the new position
        let position = vek::Vec3::new(packet.x as f32, packet.y as f32, packet.z as f32);

        entity.teleport(session, position, packet.yaw, packet.pitch, packet.on_ground);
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
