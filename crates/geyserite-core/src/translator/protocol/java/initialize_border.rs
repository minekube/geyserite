//! Initialize border translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaInitializeBorderTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaInitializeBorderTranslator.java
//!
//! Sets all world border properties at once.

use geyserite_protocol_java::packets::ClientboundInitializeBorderPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaInitializeBorderTranslator;

impl PacketTranslator<ClientboundInitializeBorderPacket> for JavaInitializeBorderTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundInitializeBorderPacket) {
        let world_border = session.world_border();

        world_border.set_center(packet.new_center_x, packet.new_center_z);
        world_border.set_old_diameter(packet.old_size);
        world_border.set_new_diameter(packet.new_size);
        world_border.set_speed(packet.lerp_time);
        world_border.set_warning_delay(packet.warning_time);
        world_border.set_warning_blocks(packet.warning_blocks);
        world_border.set_resizing(packet.lerp_time > 0);
        world_border.set_absolute_max_size(packet.new_absolute_max_size);

        world_border.update();
    }
}
