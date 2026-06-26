//! Initialize border translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaInitializeBorderTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaInitializeBorderTranslator.java
//!
//! Sets all world border properties at once.
//! Updated in c1fb7f789 to use createMoving/createStatic.

use geyserite_protocol_java::packets::ClientboundInitializeBorderPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaInitializeBorderTranslator;

impl PacketTranslator<ClientboundInitializeBorderPacket> for JavaInitializeBorderTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundInitializeBorderPacket) {
        let world_border = session.world_border();

        world_border.set_center(packet.new_center_x, packet.new_center_z);
        world_border.set_absolute_max_size(packet.new_absolute_max_size);
        world_border.set_warning_blocks(packet.warning_blocks);
        world_border.set_warning_delay(packet.warning_time);

        // See WorldBorder#lerpSizeBetween mojmap
        if packet.lerp_time > 0 && packet.old_size != packet.new_size {
            world_border.create_moving(packet.old_size, packet.new_size, packet.lerp_time);
        } else {
            world_border.create_static(packet.new_size);
        }
    }
}
