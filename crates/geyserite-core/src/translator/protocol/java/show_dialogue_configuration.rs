//! Java show dialog (configuration) translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogueConfigurationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogueConfigurationTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundShowDialogConfigurationPacket;

use crate::session::dialog::Dialog;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaShowDialogueConfigurationTranslator;

impl PacketTranslator<ClientboundShowDialogConfigurationPacket> for JavaShowDialogueConfigurationTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundShowDialogConfigurationPacket) {
        session.prepare_for_configuration_form();
        session.dialog_manager().open_read(session, Dialog::from_nbt(session, &packet.dialog));
    }
}
