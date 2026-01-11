//! Java teleport entity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaTeleportEntityPacket;

/// Java teleport entity translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaTeleportEntityTranslator.java
pub struct JavaTeleportEntityTranslator;

impl PacketTranslator<JavaTeleportEntityPacket> for JavaTeleportEntityTranslator {
    fn translate(&self, session: &mut GeyserSession, packet: &JavaTeleportEntityPacket) {
        if let Some(entity) = session.get_entity_cache().get_entity_by_java_id(packet.entity_id) {
            entity.teleport(packet.x, packet.y, packet.z, packet.yaw, packet.pitch, packet.on_ground);
        }
    }
}
