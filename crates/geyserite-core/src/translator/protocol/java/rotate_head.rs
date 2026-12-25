//! Java RotateHead translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRotateHeadTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundRotateHeadPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaRotateHeadTranslator;

impl PacketTranslator<ClientboundRotateHeadPacket> for JavaRotateHeadTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRotateHeadPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let cx = entity.cx(session);
        // It is sent in steps of 1/256 of a full turn
        cx.class().update_head_look_rotation(cx, f32::from(packet.head_yaw) * (360.0 / 256.0));
    }
}
