//! Java set border warning distance translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDistanceTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDistanceTranslator.java

use crate::session::GeyserSession;
use crate::translator::protocol::PacketTranslator;
use geyserite_protocol_java::packets::clientbound::JavaSetBorderWarningDistancePacket;

/// Java set border warning distance translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDistanceTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDistanceTranslator.java
pub struct JavaSetBorderWarningDistanceTranslator;

impl PacketTranslator<JavaSetBorderWarningDistancePacket> for JavaSetBorderWarningDistanceTranslator {
    fn translate(&self, _session: &mut GeyserSession, _packet: &JavaSetBorderWarningDistancePacket) {
        // Empty implementation as in Java
    }
}
