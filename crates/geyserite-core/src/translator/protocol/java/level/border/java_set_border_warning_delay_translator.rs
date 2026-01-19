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
    fn translate(&self, session: &mut GeyserSession, packet: &JavaSetBorderWarningDelayPacket) {
        let world_border = session.world_border();
        world_border.set_warning_delay(packet.warning_delay);
        world_border.update();
    }
}
