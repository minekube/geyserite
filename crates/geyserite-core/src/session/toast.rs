//! Ported from: org/geysermc/geyser/session/GeyserSession.java (`sendToast`)

use bedrock_protocol_rs::packet::ToastRequestPacket;

use super::GeyserSession;

impl GeyserSession {
    /// Shows a message at the top of the screen for a moment. Both texts are in Bedrock's legacy
    /// format.
    pub fn send_toast(&self, title: &str, content: &str) {
        self.send_packet(&ToastRequestPacket::new(title, content));
    }
}
