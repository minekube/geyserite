//! Java entity rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityRotPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaMoveEntityRotTranslator;

impl PacketTranslator<ClientboundMoveEntityRotPacket> for JavaMoveEntityRotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityRotPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let cx = entity.cx(session);
        cx.class().update_rotation(cx, packet.yaw, packet.pitch, packet.on_ground);
    }
}
