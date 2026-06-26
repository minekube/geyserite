//! Set border lerp size translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderLerpSizeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderLerpSizeTranslator.java
//!
//! Animates the world border size change over time.
//! Updated in 264c4f1a4 and c1fb7f789 to use createMoving/createStatic.

use geyserite_protocol_java::packets::ClientboundSetBorderLerpSizePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSetBorderLerpSizeTranslator;

impl PacketTranslator<ClientboundSetBorderLerpSizePacket> for JavaSetBorderLerpSizeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetBorderLerpSizePacket) {
        let world_border = session.world_border();

        if packet.lerp_time > 0 && packet.old_size != packet.new_size {
            world_border.create_moving(packet.old_size, packet.new_size, packet.lerp_time);
        } else {
            world_border.create_static(packet.new_size);
        }
    }
}
