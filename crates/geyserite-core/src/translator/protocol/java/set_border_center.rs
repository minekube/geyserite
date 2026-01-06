//! Set border center translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderCenterTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/border/JavaSetBorderCenterTranslator.java
//!
//! Updates the world border center position.

use geyserite_protocol_java::packets::ClientboundSetBorderCenterPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSetBorderCenterTranslator;

impl PacketTranslator<ClientboundSetBorderCenterPacket> for JavaSetBorderCenterTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetBorderCenterPacket) {
        let world_border = session.world_border();

        world_border.set_center(packet.new_center_x, packet.new_center_z);
        world_border.update();
    }
}
