//! Java show dialog configuration translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogueConfigurationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogueConfigurationTranslator.java
//!
//! Handles showing server-side dialogs during configuration phase.

use crate::session::dialog::Dialog;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java show dialog configuration packet
///
/// Unlike the game-state packet, MCProtocolLib's configuration-phase variant carries a bare
/// `NbtMap` (no `Holder` wrapper) - dialogs shown during configuration are always inline.
#[derive(Debug, Clone)]
pub struct ClientboundShowDialogConfigurationPacket {
    /// Inline dialog NBT compound tag
    pub dialog: nbtx::Value,
}

/// Translator for Java show dialog configuration packets
pub struct JavaShowDialogueConfigurationTranslator;

impl PacketTranslator<ClientboundShowDialogConfigurationPacket>
    for JavaShowDialogueConfigurationTranslator
{
    fn translate(&self, session: &GeyserSession, packet: ClientboundShowDialogConfigurationPacket) {
        match Dialog::from_nbt(session, &packet.dialog) {
            Some(dialog) => {
                tracing::debug!("Showing configuration dialog: {:?}", dialog.dialog_type);
                session.dialog_manager().open_dialog(dialog);
            }
            None => {
                log_invalid_configuration_dialog();
            }
        }
    }
}

pub(crate) fn log_invalid_configuration_dialog() {
    tracing::warn!("Failed to parse ShowDialogConfiguration dialog NBT (content=redacted)");
}

impl JavaShowDialogueConfigurationTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaShowDialogueConfigurationTranslator {
    fn default() -> Self {
        Self::new()
    }
}
