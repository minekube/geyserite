//! Java show dialog configuration translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogueConfigurationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogueConfigurationTranslator.java
//!
//! Handles showing server-side dialogs during configuration phase.

use crate::session::cache::{Dialog, DialogOption as CacheDialogOption};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

use super::show_dialog_game::DialogData;

/// Java show dialog configuration packet
#[derive(Debug, Clone)]
pub struct ClientboundShowDialogConfigurationPacket {
    /// Dialog to show
    pub dialog: DialogData,
}

/// Translator for Java show dialog configuration packets
pub struct JavaShowDialogConfigurationTranslator;

impl PacketTranslator<ClientboundShowDialogConfigurationPacket>
    for JavaShowDialogConfigurationTranslator
{
    fn translate(&self, session: &GeyserSession, packet: ClientboundShowDialogConfigurationPacket) {
        tracing::debug!(
            "Showing configuration dialog: {:?}",
            packet.dialog.dialog_type
        );

        // Convert packet dialog to cache dialog
        let dialog = Dialog {
            dialog_type: packet.dialog.dialog_type,
            title: packet.dialog.title,
            body: packet.dialog.body,
            options: packet
                .dialog
                .options
                .into_iter()
                .map(|opt| CacheDialogOption {
                    text: opt.text,
                    id: opt.id,
                })
                .collect(),
        };

        // Open the dialog through the dialog manager
        session.open_dialog(dialog);
    }
}

impl JavaShowDialogConfigurationTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaShowDialogConfigurationTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundShowDialogConfigurationPacket {
            dialog: DialogData {
                dialog_type: "config".to_string(),
                title: None,
                body: None,
                options: vec![],
            },
        };
        assert_eq!(packet.dialog.dialog_type, "config");
    }
}
