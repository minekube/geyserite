//! Java block changed ack translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaBlockChangedAckTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaBlockChangedAckTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaBlockChangedAckPacket;

/// Java block changed ack translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaBlockChangedAckTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaBlockChangedAckTranslator.java
pub struct JavaBlockChangedAckTranslator;

impl PacketTranslator<JavaBlockChangedAckPacket> for JavaBlockChangedAckTranslator {
    fn translate(&self, session: &mut GeyserSession, _packet: &JavaBlockChangedAckPacket) {
        session.set_pending_confirmed_teleport(session.pending_confirmed_teleport() + 1);
    }
}
