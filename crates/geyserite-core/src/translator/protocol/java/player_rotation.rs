//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerRotationTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundPlayerRotationPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaPlayerRotationTranslator;

impl PacketTranslator<ClientboundPlayerRotationPacket> for JavaPlayerRotationTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerRotationPacket) {
        let (yaw, pitch) = (packet.y_rot, packet.x_rot);
        session.player_entity().update_own_rotation(session, yaw, pitch, yaw);
    }
}
