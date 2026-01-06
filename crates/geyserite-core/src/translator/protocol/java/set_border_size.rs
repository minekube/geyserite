//! Set border size translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderSizeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderSizeTranslator.java
//!
//! Immediately sets the world border size (no animation).

use geyserite_protocol_java::packets::ClientboundSetBorderSizePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSetBorderSizeTranslator;

impl PacketTranslator<ClientboundSetBorderSizePacket> for JavaSetBorderSizeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetBorderSizePacket) {
        let world_border = session.world_border();

        // Set both old and new to the same value (no lerping)
        world_border.set_old_diameter(packet.size);
        world_border.set_new_diameter(packet.size);
        world_border.set_resizing(false);

        world_border.update();
    }
}
