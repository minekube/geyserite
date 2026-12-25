//! Java show dialog game translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogGameTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogGameTranslator.java
//!
//! Handles showing server-side dialogs during gameplay.

use crate::session::dialog::Dialog;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java show dialog game packet
#[derive(Debug, Clone)]
pub struct ClientboundShowDialogGamePacket {
    /// Inline dialog NBT compound tag.
    ///
    /// Only the inline (`registryId == 0`) case of the wire `Holder<NbtMap>` is handled
    /// here - a registry-ID reference requires the `minecraft:dialog` registry
    /// (`JavaRegistries.DIALOG`), which this port has not yet implemented (see
    /// `DialogManager::open_dialog_by_key`), so registry-referenced dialogs are dropped
    /// with an explicit log rather than guessed at. See `network::java_handler`'s
    /// `handle_show_dialog_game` for that dispatch.
    pub dialog: nbtx::Value,
}

/// Translator for Java show dialog game packets
pub struct JavaShowDialogGameTranslator;

impl PacketTranslator<ClientboundShowDialogGamePacket> for JavaShowDialogGameTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundShowDialogGamePacket) {
        match Dialog::from_nbt(session, &packet.dialog) {
            Some(dialog) => {
                tracing::debug!("Showing game dialog: {:?}", dialog.dialog_type);
                session.dialog_manager().open_dialog(dialog);
            }
            None => {
                log_invalid_game_dialog();
            }
        }
    }
}

/// Inline dialog NBT can contain arbitrary server/player text; do not debug-print it.
pub(crate) fn log_invalid_game_dialog() {
    tracing::warn!("Failed to parse ShowDialogGame dialog NBT (content=redacted)");
}

impl JavaShowDialogGameTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaShowDialogGameTranslator {
    fn default() -> Self {
        Self::new()
    }
}
