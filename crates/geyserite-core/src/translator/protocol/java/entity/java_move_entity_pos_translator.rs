//! Java move entity position translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaMoveEntityPosPacket;

/// Java move entity position translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java
pub struct JavaMoveEntityPosTranslator;

impl PacketTranslator<JavaMoveEntityPosPacket> for JavaMoveEntityPosTranslator {
    fn translate(&self, session: &mut GeyserSession, packet: &JavaMoveEntityPosPacket) {
        if let Some(entity) = session.get_entity_cache().get_entity_by_java_id(packet.entity_id) {
            entity.move_relative(packet.move_x, packet.move_y, packet.move_z, entity.yaw(), entity.pitch(), packet.on_ground);
        }
    }
}
