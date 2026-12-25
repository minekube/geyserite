//! Java entity position and rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityPosRotPacket;

use super::move_entity_pos::blocks;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaMoveEntityPosRotTranslator;

impl PacketTranslator<ClientboundMoveEntityPosRotPacket> for JavaMoveEntityPosRotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityPosRotPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let cx = entity.cx(session);
        let delta = blocks(packet.delta_x, packet.delta_y, packet.delta_z);
        cx.class().update_position_and_rotation(cx, delta, packet.yaw, packet.pitch, packet.on_ground);
    }
}
