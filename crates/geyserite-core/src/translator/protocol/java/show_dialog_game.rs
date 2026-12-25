//! Java show dialog translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogGameTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogGameTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundShowDialogGamePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaShowDialogGameTranslator;

impl PacketTranslator<ClientboundShowDialogGamePacket> for JavaShowDialogGameTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundShowDialogGamePacket) {
        session.dialog_manager().open_holder(session, &packet.dialog);
    }
}
