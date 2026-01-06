//! Set border lerp size translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderLerpSizeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderLerpSizeTranslator.java
//!
//! Animates the world border size change over time.

use geyserite_protocol_java::packets::ClientboundSetBorderLerpSizePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSetBorderLerpSizeTranslator;

impl PacketTranslator<ClientboundSetBorderLerpSizePacket> for JavaSetBorderLerpSizeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetBorderLerpSizePacket) {
        let world_border = session.world_border();

        world_border.set_old_diameter(packet.old_size);
        world_border.set_new_diameter(packet.new_size);
        world_border.set_speed(packet.lerp_time);
        world_border.set_resizing(true);

        world_border.update();
    }
}
