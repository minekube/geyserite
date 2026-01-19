//! Packet violation warning packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PacketViolationWarningPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PacketViolationWarningPacket.java
//!
//! Packet ID: 156
//!
//! Sent by the client when it detects a protocol violation.

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Violation type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum ViolationType {
    #[default]
    Unknown = -1,
    MalformedPacket = 0,
}

impl From<i32> for ViolationType {
    fn from(value: i32) -> Self {
        match value {
            0 => ViolationType::MalformedPacket,
            _ => ViolationType::Unknown,
        }
    }
}

/// Violation severity
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum ViolationSeverity {
    #[default]
    Unknown = -1,
    Warning = 0,
    FinalWarning = 1,
    TerminatingConnection = 2,
}

impl From<i32> for ViolationSeverity {
    fn from(value: i32) -> Self {
        match value {
            0 => ViolationSeverity::Warning,
            1 => ViolationSeverity::FinalWarning,
            2 => ViolationSeverity::TerminatingConnection,
            _ => ViolationSeverity::Unknown,
        }
    }
}

/// Packet ID: 156
///
/// Sent by the client when it detects a protocol violation.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PacketViolationWarningPacket.java
#[derive(Debug, Clone, Default)]
pub struct PacketViolationWarningPacket {
    /// Type of violation
    pub violation_type: ViolationType,
    /// Severity of the violation
    pub severity: ViolationSeverity,
    /// Packet ID that caused the violation
    pub packet_id: i32,
    /// Context/description of the violation
    pub context: String,
}

impl BedrockPacket for PacketViolationWarningPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // Not in our enum yet
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for PacketViolationWarningPacket {
    fn packet_id() -> u32 {
        156
    }

    // Protocol version reserved for future version-specific serialization
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.violation_type as i32);
        buf.write_var_int(self.severity as i32);
        buf.write_var_int(self.packet_id);
        buf.write_string(&self.context);
        Ok(())
    }

    // Protocol version reserved for future version-specific deserialization
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let violation_type = ViolationType::from(buf.read_var_int()?);
        let severity = ViolationSeverity::from(buf.read_var_int()?);
        let packet_id = buf.read_var_int()?;
        let context = buf.read_string()?;

        Ok(Self {
            violation_type,
            severity,
            packet_id,
            context,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let original = PacketViolationWarningPacket {
            violation_type: ViolationType::MalformedPacket,
            severity: ViolationSeverity::Warning,
            packet_id: 42,
            context: "Test violation".to_string(),
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PacketViolationWarningPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.violation_type, ViolationType::MalformedPacket);
        assert_eq!(decoded.severity, ViolationSeverity::Warning);
        assert_eq!(decoded.packet_id, 42);
        assert_eq!(decoded.context, "Test violation");
    }
}
