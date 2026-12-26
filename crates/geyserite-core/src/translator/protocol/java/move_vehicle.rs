//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveVehicleTranslator.java

pub use geyserite_protocol_java::packets::ClientboundMoveVehiclePacket;

use crate::entity::class::{Cx, Rotation};
use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaMoveVehicleTranslator;

impl PacketTranslator<ClientboundMoveVehiclePacket> for JavaMoveVehicleTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveVehiclePacket) {
        let Some(vehicle) = session.player_entity().vehicle_entity(session) else { return };
        let position = Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
        session.sync_client_vehicle_position(vehicle.geyser_id(), [packet.x, packet.y, packet.z]);
        let rotation = Rotation { yaw: packet.y_rot, pitch: packet.x_rot, head_yaw: vehicle.base().head_yaw() };
        let cx = Cx::new(session, vehicle.as_ref());
        cx.class().move_absolute(cx, position, rotation, false, true);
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
            y_rot: 45.0,
            x_rot: 10.0,
        };
        assert_eq!(packet.y, 64.0);
        assert_eq!(packet.y_rot, 45.0);
        assert_eq!(packet.x_rot, 10.0);
    }
}
