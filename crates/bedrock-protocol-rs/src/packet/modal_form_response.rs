//! Modal form response packet
//!
//! Client response to a form request.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ModalFormResponsePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ModalFormResponsePacket.java
//!
//! Packet ID: 101

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Reason for form cancellation (v544+)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ModalFormCancelReason {
    /// User closed the form
    #[default]
    UserClosed = 0,
    /// User was busy
    UserBusy = 1,
}

impl TryFrom<u8> for ModalFormCancelReason {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::UserClosed),
            1 => Ok(Self::UserBusy),
            _ => Err(ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// Packet ID: 101
///
/// Client response to a modal form request. Contains the form ID
/// and the response data (JSON for custom forms, button index for simple forms).
///
/// ## Version History
/// - v291: Base format (formId, formData as String)
/// - v544: formData becomes Optional, added cancelReason field
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ModalFormResponsePacket.java
#[derive(Debug, Clone, Default)]
pub struct ModalFormResponsePacket {
    /// Form identifier matching the request
    pub form_id: u32,

    /// Response data (None if cancelled in v544+)
    /// - Simple form: Button index as string (e.g., "0", "1")
    /// - Modal form: "true" or "false"
    /// - Custom form: JSON array of values
    pub form_data: Option<String>,

    /// Cancellation reason (v544+, None if form was submitted)
    pub cancel_reason: Option<ModalFormCancelReason>,
}

impl BedrockPacket for ModalFormResponsePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ModalFormResponse
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ModalFormResponsePacket {
    fn packet_id() -> u32 {
        101
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.form_id);

        if version >= 544 {
            // v544+: Optional formData and cancelReason
            if let Some(ref data) = self.form_data {
                buf.put_u8(1); // has value
                buf.write_string(data);
            } else {
                buf.put_u8(0); // no value
            }

            if let Some(reason) = self.cancel_reason {
                buf.put_u8(1); // has value
                buf.put_u8(reason as u8);
            } else {
                buf.put_u8(0); // no value
            }
        } else {
            // v291-v543: formData as required String
            let data = self.form_data.as_deref().unwrap_or("");
            buf.write_string(data);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let form_id = buf.read_unsigned_var_int()?;

        let (form_data, cancel_reason) = if version >= 544 {
            // v544+: Optional fields
            let has_data = if buf.remaining() > 0 {
                buf.get_u8() != 0
            } else {
                false
            };
            let form_data = if has_data {
                Some(buf.read_string()?)
            } else {
                None
            };

            let has_reason = if buf.remaining() > 0 {
                buf.get_u8() != 0
            } else {
                false
            };
            let cancel_reason = if has_reason {
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Some(ModalFormCancelReason::try_from(buf.get_u8())?)
            } else {
                None
            };

            (form_data, cancel_reason)
        } else {
            // v291-v543: formData as required String
            let data = buf.read_string()?;
            let form_data = if data.is_empty() { None } else { Some(data) };
            (form_data, None)
        };

        Ok(Self {
            form_id,
            form_data,
            cancel_reason,
        })
    }
}

impl ModalFormResponsePacket {
    /// Create a new form response
    pub fn new(form_id: u32, form_data: impl Into<String>) -> Self {
        Self {
            form_id,
            form_data: Some(form_data.into()),
            cancel_reason: None,
        }
    }

    /// Create a cancelled form response (v544+)
    pub fn cancelled(form_id: u32, reason: ModalFormCancelReason) -> Self {
        Self {
            form_id,
            form_data: None,
            cancel_reason: Some(reason),
        }
    }

    /// Check if the form was cancelled
    pub fn is_cancelled(&self) -> bool {
        self.cancel_reason.is_some()
    }

    /// Get the button index for a simple form response
    pub fn button_index(&self) -> Option<u32> {
        self.form_data.as_ref()?.parse().ok()
    }

    /// Get the boolean value for a modal form response
    pub fn modal_value(&self) -> Option<bool> {
        match self.form_data.as_deref()? {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_modal_form_response_roundtrip_v291() {
        let original = ModalFormResponsePacket::new(42, "0");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ModalFormResponsePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.form_id, 42);
        assert_eq!(decoded.form_data, Some("0".to_string()));
        assert!(decoded.cancel_reason.is_none());
    }

    #[test]
    fn test_modal_form_response_roundtrip_v544() {
        let original = ModalFormResponsePacket::new(123, r#"["test", 42]"#);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 544).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ModalFormResponsePacket::deserialize(&mut read_buf, 544).unwrap();

        assert_eq!(decoded.form_id, 123);
        assert_eq!(decoded.form_data, Some(r#"["test", 42]"#.to_string()));
        assert!(decoded.cancel_reason.is_none());
    }

    #[test]
    fn test_modal_form_response_cancelled_v544() {
        let original = ModalFormResponsePacket::cancelled(99, ModalFormCancelReason::UserClosed);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 544).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ModalFormResponsePacket::deserialize(&mut read_buf, 544).unwrap();

        assert_eq!(decoded.form_id, 99);
        assert!(decoded.form_data.is_none());
        assert_eq!(
            decoded.cancel_reason,
            Some(ModalFormCancelReason::UserClosed)
        );
        assert!(decoded.is_cancelled());
    }

    #[test]
    fn test_button_index_helper() {
        let response = ModalFormResponsePacket::new(1, "2");
        assert_eq!(response.button_index(), Some(2));

        let invalid = ModalFormResponsePacket::new(1, "not a number");
        assert_eq!(invalid.button_index(), None);
    }

    #[test]
    fn test_modal_value_helper() {
        let yes = ModalFormResponsePacket::new(1, "true");
        assert_eq!(yes.modal_value(), Some(true));

        let no = ModalFormResponsePacket::new(1, "false");
        assert_eq!(no.modal_value(), Some(false));
    }
}
