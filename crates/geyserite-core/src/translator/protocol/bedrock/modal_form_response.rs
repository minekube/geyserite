//! Bedrock modal form response translator
//!
//! Ported from: org/geysermc/geyser/network/UpstreamPacketHandler.java (handle method)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/UpstreamPacketHandler.java
//!
//! Handles form responses from Bedrock clients.
//! For Floodgate forms, the response is sent back to the Java server via custom payload.

use bedrock_protocol_rs::packet::ModalFormResponsePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

use super::super::java::custom_payload::channels;

/// Translator for Bedrock modal form responses
pub struct BedrockModalFormResponseTranslator;

impl PacketTranslator<ModalFormResponsePacket> for BedrockModalFormResponseTranslator {
    fn translate(&self, session: &GeyserSession, packet: ModalFormResponsePacket) {
        // Check if this is a Floodgate form
        if let Some((form_id, id_byte1, id_byte2)) = session.get_floodgate_form_id() {
            if form_id == packet.form_id {
                // This is a Floodgate form response - send it back to Java server
                self.handle_floodgate_form_response(session, &packet, id_byte1, id_byte2);

                // Clear the Floodgate form ID
                session.clear_floodgate_form_id();
                session.set_current_form_id(None);
                return;
            }
        }

        // Not a Floodgate form - handle via internal form cache
        self.handle_internal_form_response(session, &packet);

        // Clear form tracking
        session.set_current_form_id(None);
    }
}

impl BedrockModalFormResponseTranslator {
    pub fn new() -> Self {
        Self
    }

    /// Handle response to a Floodgate form
    ///
    /// Floodgate form responses are sent back to the Java server via custom payload.
    /// Format: [id_byte1, id_byte2, response_data...]
    fn handle_floodgate_form_response(
        &self,
        session: &GeyserSession,
        packet: &ModalFormResponsePacket,
        id_byte1: u8,
        id_byte2: u8,
    ) {
        // Build the response payload
        let response_data = if packet.is_cancelled() || packet.form_data.is_none() {
            // Form was cancelled - just send the ID bytes
            vec![id_byte1, id_byte2]
        } else {
            // Form was submitted - include response data
            let response = packet.form_data.as_deref().unwrap_or("");
            let mut data = vec![id_byte1, id_byte2];
            data.extend_from_slice(response.as_bytes());
            data
        };

        tracing::debug!(
            "Sending Floodgate form response: form_id={}, cancelled={}, data_len={}",
            packet.form_id,
            packet.is_cancelled(),
            response_data.len()
        );

        // Send the response back to the Java server
        session.send_downstream_plugin_message(channels::FORM, &response_data);
    }

    /// Handle response to an internal form (e.g., settings, advancements)
    fn handle_internal_form_response(&self, session: &GeyserSession, packet: &ModalFormResponsePacket) {
        // Use the form cache to handle the response
        let response_data = if packet.is_cancelled() {
            log_modal_form_response(packet.form_id, true, 0);
            None
        } else {
            log_modal_form_response(
                packet.form_id,
                false,
                packet.form_data.as_ref().map_or(0, String::len),
            );
            packet.form_data.as_deref()
        };

        // Dispatch to the form cache - it will call the registered handler
        let handled = session.form_cache().handle_response(packet.form_id, response_data);
        if !handled {
            tracing::trace!("Form {} had no registered handler", packet.form_id);
        }
    }
}

/// Form data can contain arbitrary user input. Diagnostics retain response shape only.
pub(crate) fn log_modal_form_response(form_id: u32, cancelled: bool, response_len: usize) {
    tracing::debug!(
        "Modal form response: form_id={form_id} cancelled={cancelled} response_len={response_len}"
    );
}

impl Default for BedrockModalFormResponseTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translator_creation() {
        let _translator = BedrockModalFormResponseTranslator::new();
    }
}
