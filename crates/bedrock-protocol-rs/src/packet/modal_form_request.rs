//! Modal form request packet
//!
//! Sends a form/dialog to the client for display.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ModalFormRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ModalFormRequestPacket.java
//!
//! Packet ID: 100

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 100
///
/// Sends a form/dialog to the client. The formData is JSON describing
/// the form type and content.
///
/// Form types:
/// - Simple form: List of buttons
/// - Modal form: Yes/No dialog
/// - Custom form: Complex form with inputs
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ModalFormRequestPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 100, internal = true)]
pub struct ModalFormRequestPacket {
    /// Unique identifier for this form (used to match responses)
    #[wire(unsigned_var_int)]
    pub form_id: u32,

    /// JSON data describing the form
    pub form_data: String,
}

impl ModalFormRequestPacket {
    /// Create a new form request
    pub fn new(form_id: u32, form_data: impl Into<String>) -> Self {
        Self {
            form_id,
            form_data: form_data.into(),
        }
    }

    /// Create a simple button form
    pub fn simple_form(form_id: u32, title: &str, content: &str, buttons: &[&str]) -> Self {
        let buttons_json: Vec<String> = buttons
            .iter()
            .map(|b| format!(r#"{{"text":"{}"}}"#, b))
            .collect();

        let form_data = format!(
            r#"{{"type":"form","title":"{}","content":"{}","buttons":[{}]}}"#,
            title,
            content,
            buttons_json.join(",")
        );

        Self::new(form_id, form_data)
    }

    /// Create a modal (yes/no) form
    pub fn modal_form(
        form_id: u32,
        title: &str,
        content: &str,
        button1: &str,
        button2: &str,
    ) -> Self {
        let form_data = format!(
            r#"{{"type":"modal","title":"{}","content":"{}","button1":"{}","button2":"{}"}}"#,
            title, content, button1, button2
        );

        Self::new(form_id, form_data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_modal_form_request_roundtrip() {
        let original = ModalFormRequestPacket::new(42, r#"{"type":"form","title":"Test"}"#);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ModalFormRequestPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.form_id, 42);
        assert_eq!(decoded.form_data, r#"{"type":"form","title":"Test"}"#);
    }

    #[test]
    fn test_simple_form_helper() {
        let form =
            ModalFormRequestPacket::simple_form(1, "Choose", "Pick an option:", &["Option 1", "Option 2"]);

        assert_eq!(form.form_id, 1);
        assert!(form.form_data.contains("\"type\":\"form\""));
        assert!(form.form_data.contains("\"title\":\"Choose\""));
        assert!(form.form_data.contains("Option 1"));
        assert!(form.form_data.contains("Option 2"));
    }

    #[test]
    fn test_modal_form_helper() {
        let form = ModalFormRequestPacket::modal_form(2, "Confirm", "Are you sure?", "Yes", "No");

        assert_eq!(form.form_id, 2);
        assert!(form.form_data.contains("\"type\":\"modal\""));
        assert!(form.form_data.contains("\"button1\":\"Yes\""));
        assert!(form.form_data.contains("\"button2\":\"No\""));
    }
}
