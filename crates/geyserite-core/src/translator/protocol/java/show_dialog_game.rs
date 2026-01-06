//! Java show dialog game translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogGameTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogGameTranslator.java
//!
//! Handles showing server-side dialogs during gameplay.

use crate::session::cache::{Dialog, DialogOption as CacheDialogOption};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Dialog data from the server
#[derive(Debug, Clone)]
pub struct DialogData {
    /// Dialog type/ID
    pub dialog_type: String,
    /// Dialog title
    pub title: Option<String>,
    /// Dialog body text
    pub body: Option<String>,
    /// Dialog options/buttons
    pub options: Vec<DialogOption>,
}

/// A dialog option/button
#[derive(Debug, Clone)]
pub struct DialogOption {
    /// Option text
    pub text: String,
    /// Option ID
    pub id: String,
}

/// Java show dialog game packet
#[derive(Debug, Clone)]
pub struct ClientboundShowDialogGamePacket {
    /// Dialog to show
    pub dialog: DialogData,
}

/// Translator for Java show dialog game packets
pub struct JavaShowDialogGameTranslator;

impl PacketTranslator<ClientboundShowDialogGamePacket> for JavaShowDialogGameTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundShowDialogGamePacket) {
        tracing::debug!("Showing game dialog: {:?}", packet.dialog.dialog_type);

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundShowDialogGamePacket {
            dialog: DialogData {
                dialog_type: "test".to_string(),
                title: Some("Test Dialog".to_string()),
                body: None,
                options: vec![],
            },
        };
        assert_eq!(packet.dialog.dialog_type, "test");
    }
}
