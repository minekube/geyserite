//! Set border warning delay translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDelayTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderWarningDelayTranslator.java
//!
//! Updates the warning delay before the border hits the player.

use geyserite_protocol_java::packets::ClientboundSetBorderWarningDelayPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSetBorderWarningDelayTranslator;

impl PacketTranslator<ClientboundSetBorderWarningDelayPacket> for JavaSetBorderWarningDelayTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetBorderWarningDelayPacket) {
        let world_border = session.world_border();

        world_border.set_warning_delay(packet.warning_delay);
        world_border.update();
    }
}
