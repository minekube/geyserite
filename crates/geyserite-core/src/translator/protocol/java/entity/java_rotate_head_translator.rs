//! Java rotate head translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRotateHeadTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaRotateHeadTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaRotateHeadPacket;

/// Java rotate head translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRotateHeadTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaRotateHeadTranslator.java
pub struct JavaRotateHeadTranslator;

impl PacketTranslator<JavaRotateHeadPacket> for JavaRotateHeadTranslator {
    fn translate(&self, session: &mut GeyserSession, packet: &JavaRotateHeadPacket) {
        if let Some(entity) = session.get_entity_cache().get_entity_by_java_id(packet.entity_id) {
            entity.update_head_look_rotation(packet.head_yaw);
        }
    }
}
