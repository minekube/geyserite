//! Set border warning distance translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDistanceTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDistanceTranslator.java
//!
//! Updates the warning distance from the border edge.

use geyserite_protocol_java::packets::ClientboundSetBorderWarningDistancePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSetBorderWarningDistanceTranslator;

impl PacketTranslator<ClientboundSetBorderWarningDistancePacket> for JavaSetBorderWarningDistanceTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetBorderWarningDistancePacket) {
        let world_border = session.world_border();

        world_border.set_warning_blocks(packet.warning_blocks);
        world_border.update();
    }
}
