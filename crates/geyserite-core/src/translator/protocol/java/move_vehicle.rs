//! Java move vehicle translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveVehicleTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveVehicleTranslator.java
//!
//! Handles vehicle movement updates from the server.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java move vehicle packet
#[derive(Debug, Clone)]
pub struct ClientboundMoveVehiclePacket {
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
}

/// Translator for Java move vehicle packets
pub struct JavaMoveVehicleTranslator;

impl PacketTranslator<ClientboundMoveVehiclePacket> for JavaMoveVehicleTranslator {
    fn translate(&self, _session: &GeyserSession, packet: ClientboundMoveVehiclePacket) {
        // Get the vehicle entity the player is riding
        // TODO: let vehicle = session.player_entity().vehicle();
        // if vehicle.is_none() { return; }

        // If it's a client-controlled vehicle, update through vehicle component
        // TODO: if let Some(client_vehicle) = vehicle.as_client_vehicle() {
        //     client_vehicle.vehicle_component().move_absolute(position);
        // }

        // Update the entity position
        // TODO: vehicle.move_absolute(position, yaw, pitch, false, true);

        tracing::trace!(
            "Vehicle move to ({}, {}, {}) yaw={} pitch={}",
            packet.x,
            packet.y,
            packet.z,
            packet.yaw,
            packet.pitch
        );
    }
}

impl JavaMoveVehicleTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaMoveVehicleTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundMoveVehiclePacket {
            x: 0.0,
            y: 64.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
        };
        assert_eq!(packet.y, 64.0);
    }
}
