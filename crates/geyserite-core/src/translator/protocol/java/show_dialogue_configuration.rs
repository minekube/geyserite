//! Java show dialog configuration translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogueConfigurationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/dialogues/JavaShowDialogueConfigurationTranslator.java
//!
//! Handles showing server-side dialogs during configuration phase.

use crate::session::dialog::{Dialog, DialogButton, DialogType};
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
pub struct JavaShowDialogueConfigurationTranslator;

impl PacketTranslator<ClientboundShowDialogConfigurationPacket>
    for JavaShowDialogueConfigurationTranslator
{
    fn translate(&self, session: &GeyserSession, packet: ClientboundShowDialogConfigurationPacket) {
        tracing::debug!(
            "Showing configuration dialog: {:?}",
            packet.dialog.dialog_type
        );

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundShowDialogConfigurationPacket {
            dialog: DialogData {
                dialog_type: "minecraft:notice".to_string(),
                title: None,
                body: None,
                buttons: vec![],
                can_close_with_escape: true,
            },
        };
        assert_eq!(packet.dialog.dialog_type, "minecraft:notice");
    }
}
