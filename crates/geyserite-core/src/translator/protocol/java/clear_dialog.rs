//! Java clear dialog translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/dialogues/JavaClearDialogTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/dialogues/JavaClearDialogTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundClearDialogPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaClearDialogTranslator;

impl PacketTranslator<ClientboundClearDialogPacket> for JavaClearDialogTranslator {
    fn translate(&self, session: &GeyserSession, _: ClientboundClearDialogPacket) {
        session.dialog_manager().close(session);
    }
}
