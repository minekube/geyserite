//! Java ticking state translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaTickingStateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaTickingStateTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaTickingStatePacket;

/// Java ticking state translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaTickingStateTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaTickingStateTranslator.java
pub struct JavaTickingStateTranslator;

impl PacketTranslator<JavaTickingStatePacket> for JavaTickingStateTranslator {
    fn translate(&self, _session: &mut GeyserSession, _packet: &JavaTickingStatePacket) {
        // Empty implementation as in Java
    }
}
