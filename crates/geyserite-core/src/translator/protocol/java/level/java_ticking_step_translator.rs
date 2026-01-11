//! Java ticking step translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaTickingStepTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaTickingStepTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaTickingStepPacket;

/// Java ticking step translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaTickingStepTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaTickingStepTranslator.java
pub struct JavaTickingStepTranslator;

impl PacketTranslator<JavaTickingStepPacket> for JavaTickingStepTranslator {
    fn translate(&self, _session: &mut GeyserSession, _packet: &JavaTickingStepPacket) {
        // Empty implementation as in Java
    }
}
