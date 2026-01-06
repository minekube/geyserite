//! Java clear dialog translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/dialogues/JavaClearDialogTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/dialogues/JavaClearDialogTranslator.java
//!
//! Handles clearing server-side dialogs.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java clear dialog packet
#[derive(Debug, Clone)]
pub struct ClientboundClearDialogPacket;

/// Translator for Java clear dialog packets
pub struct JavaClearDialogTranslator;

impl PacketTranslator<ClientboundClearDialogPacket> for JavaClearDialogTranslator {
    fn translate(&self, session: &GeyserSession, _packet: ClientboundClearDialogPacket) {
        tracing::debug!("Clearing dialog");

        // Close the current dialog
        session.close_dialog();
    }
}

impl JavaClearDialogTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaClearDialogTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let _packet = ClientboundClearDialogPacket;
    }
}
