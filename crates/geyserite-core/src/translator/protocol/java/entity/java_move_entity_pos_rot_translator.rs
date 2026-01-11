//! Java move entity position and rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaMoveEntityPosRotPacket;

/// Java move entity position and rotation translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosRotTranslator.java
pub struct JavaMoveEntityPosRotTranslator;

impl PacketTranslator<JavaMoveEntityPosRotPacket> for JavaMoveEntityPosRotTranslator {
    fn translate(&self, session: &mut GeyserSession, packet: &JavaMoveEntityPosRotPacket) {
        if let Some(entity) = session.get_entity_cache().get_entity_by_java_id(packet.entity_id) {
            entity.move_relative(packet.move_x, packet.move_y, packet.move_z, packet.yaw, packet.pitch, packet.on_ground);
        }
    }
}
