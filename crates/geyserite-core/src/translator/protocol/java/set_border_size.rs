//! Set border size translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderSizeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderSizeTranslator.java
//!
//! Immediately sets the world border size (no animation).
//! Updated in c1fb7f789 to use createStatic.

use geyserite_protocol_java::packets::ClientboundSetBorderSizePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSetBorderSizeTranslator;

impl PacketTranslator<ClientboundSetBorderSizePacket> for JavaSetBorderSizeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetBorderSizePacket) {
        let world_border = session.world_border();
        world_border.create_static(packet.size);
    }
}
