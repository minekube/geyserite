//! Java move entity rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaMoveEntityRotPacket;

/// Java move entity rotation translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityRotTranslator.java
pub struct JavaMoveEntityRotTranslator;

impl PacketTranslator<JavaMoveEntityRotPacket> for JavaMoveEntityRotTranslator {
    fn translate(&self, session: &mut GeyserSession, packet: &JavaMoveEntityRotPacket) {
        if let Some(entity) = session.get_entity_cache().get_entity_by_java_id(packet.entity_id) {
            entity.update_rotation(packet.yaw, packet.pitch, packet.on_ground);
        }
    }
}
