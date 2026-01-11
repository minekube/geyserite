//! Java player rotation translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerRotationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerRotationTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaPlayerRotationPacket;

/// Java player rotation translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerRotationTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerRotationTranslator.java
pub struct JavaPlayerRotationTranslator;

impl PacketTranslator<JavaPlayerRotationPacket> for JavaPlayerRotationTranslator {
    fn translate(&self, session: &mut GeyserSession, packet: &JavaPlayerRotationPacket) {
        session.set_yaw(packet.yaw);
        session.set_pitch(packet.pitch);
    }
}
