//! Java set border warning delay translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDelayTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDelayTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaSetBorderWarningDelayPacket;

/// Java set border warning delay translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDelayTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDelayTranslator.java
pub struct JavaSetBorderWarningDelayTranslator;

impl PacketTranslator<JavaSetBorderWarningDelayPacket> for JavaSetBorderWarningDelayTranslator {
    fn translate(&self, _session: &mut GeyserSession, _packet: &JavaSetBorderWarningDelayPacket) {
        // Empty implementation as in Java
    }
}
