//! Java show dialog game translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogGameTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogGameTranslator.java
//!
//! Handles showing server-side dialogs during gameplay.

use crate::session::dialog::{Dialog, DialogButton, DialogType};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Dialog data from the server packet
#[derive(Debug, Clone)]
pub struct DialogData {
    /// Dialog type key (e.g., "minecraft:notice")
    pub dialog_type: String,
    /// Dialog title
    pub title: Option<String>,
    /// Dialog body text
    pub body: Option<String>,
    /// Dialog buttons/options
    pub buttons: Vec<DialogButtonData>,
    /// Whether the dialog can be closed with escape
    pub can_close_with_escape: bool,
}

/// A dialog button from the packet
#[derive(Debug, Clone)]
pub struct DialogButtonData {
    /// Button text
    pub text: String,
    /// Button ID/action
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

        // Convert packet dialog to our Dialog type
        let dialog_type = DialogType::from_str(&packet.dialog.dialog_type)
            .unwrap_or(DialogType::Notice);

        let buttons: Vec<DialogButton> = packet.dialog.buttons
            .into_iter()
            .map(|b| DialogButton::new(b.text, None))
            .collect();

        let labels = packet.dialog.body
            .map(|b| vec![b])
            .unwrap_or_default();

        let dialog = Dialog {
            dialog_type,
            title: packet.dialog.title.unwrap_or_default(),
            external_title: None,
            can_close_with_escape: packet.dialog.can_close_with_escape,
            after_action: Default::default(),
            labels,
            inputs: Vec::new(),
            default_inputs: Default::default(),
            buttons,
            on_cancel: None,
            exit_button: None,
        };

        // Open the dialog through the dialog manager
        session.dialog_manager().open_dialog(dialog);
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
                dialog_type: "minecraft:notice".to_string(),
                title: Some("Test Dialog".to_string()),
                body: Some("Body text".to_string()),
                buttons: vec![
                    DialogButtonData {
                        text: "OK".to_string(),
                        id: "ok".to_string(),
                    },
                ],
                can_close_with_escape: true,
            },
        };
        assert_eq!(packet.dialog.dialog_type, "minecraft:notice");
    }
}
