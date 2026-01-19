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
    fn translate(&self, session: &mut GeyserSession, packet: &JavaSetBorderWarningDistancePacket) {
        let world_border = session.world_border();
        world_border.set_warning_blocks(packet.warning_blocks);
        world_border.update();
    }
}
