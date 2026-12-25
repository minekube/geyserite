//! Java entity position translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityPosPacket;

use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaMoveEntityPosTranslator;

impl PacketTranslator<ClientboundMoveEntityPosPacket> for JavaMoveEntityPosTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityPosPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let cx = entity.cx(session);
        let delta = blocks(packet.delta.total());
        cx.class().move_relative(cx, delta, cx.rotation(), packet.on_ground);
    }
}

/// Java sends the movement in steps of 1/4096 blocks
pub(super) fn blocks(steps: [f64; 3]) -> Vec3f {
    let [x, y, z] = steps.map(|steps| (steps / 4096.0) as f32);
    Vec3f::new(x, y, z)
}
