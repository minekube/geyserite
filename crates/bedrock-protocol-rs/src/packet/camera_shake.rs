//! Camera shake packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraShakePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraShakePacket.java
//!
//! Packet ID: 159
//! Added in v419

use bedrock_protocol_macros::BedrockPacket;

/// Camera shake type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CameraShakeType {
    #[default]
    Positional = 0,
    Rotational = 1,
}

impl TryFrom<u8> for CameraShakeType {
    type Error = crate::types::ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(CameraShakeType::Positional),
            1 => Ok(CameraShakeType::Rotational),
            _ => Err(crate::types::ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// Camera shake action (added in v428)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CameraShakeAction {
    #[default]
    Add = 0,
    Stop = 1,
}

impl TryFrom<u8> for CameraShakeAction {
    type Error = crate::types::ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(CameraShakeAction::Add),
            1 => Ok(CameraShakeAction::Stop),
            _ => Err(crate::types::ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// Packet ID: 159
///
/// Causes the client's camera view to shake with a specified intensity and duration.
///
/// ## Version History
/// - v419: Initial version (intensity, duration, shakeType)
/// - v428: Added shakeAction field
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraShakePacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 159, internal = true)]
pub struct CameraShakePacket {
    /// Intensity to shake the player's camera view
    pub intensity: f32,

    /// Duration in seconds to shake the camera
    pub duration: f32,

    /// Type of shake (positional or rotational)
    #[wire(U8)]
    pub shake_type: CameraShakeType,

    /// Action (add shake or stop shaking)
    #[since(428)]
    #[wire(U8)]
    pub shake_action: CameraShakeAction,
}

impl CameraShakePacket {
    /// Create a positional camera shake
    pub fn positional(intensity: f32, duration: f32) -> Self {
        Self {
            intensity,
            duration,
            shake_type: CameraShakeType::Positional,
            shake_action: CameraShakeAction::Add,
        }
    }

    /// Create a rotational camera shake
    pub fn rotational(intensity: f32, duration: f32) -> Self {
        Self {
            intensity,
            duration,
            shake_type: CameraShakeType::Rotational,
            shake_action: CameraShakeAction::Add,
        }
    }

    /// Create a stop shake action
    pub fn stop() -> Self {
        Self {
            intensity: 0.0,
            duration: 0.0,
            shake_type: CameraShakeType::Positional,
            shake_action: CameraShakeAction::Stop,
        }
    }
}

crate::wire::wire_id!(CameraShakeType: u8, CameraShakeAction: u8);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_camera_shake_roundtrip_v419() {
        let original = CameraShakePacket::positional(1.5, 2.0);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 419).unwrap();

        // v419: f32 + f32 + u8 = 9 bytes (no shake_action)
        assert_eq!(buf.len(), 9);

        let mut read_buf = buf.freeze();
        let decoded = CameraShakePacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.intensity, 1.5);
        assert_eq!(decoded.duration, 2.0);
        assert_eq!(decoded.shake_type, CameraShakeType::Positional);
    }

    #[test]
    fn test_camera_shake_v428_adds_action() {
        let original = CameraShakePacket::rotational(0.5, 1.0);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 428).unwrap();

        // v428: f32 + f32 + u8 + u8 = 10 bytes
        assert_eq!(buf.len(), 10);

        let mut read_buf = buf.freeze();
        let decoded = CameraShakePacket::deserialize(&mut read_buf, 428).unwrap();

        assert_eq!(decoded.intensity, 0.5);
        assert_eq!(decoded.duration, 1.0);
        assert_eq!(decoded.shake_type, CameraShakeType::Rotational);
        assert_eq!(decoded.shake_action, CameraShakeAction::Add);
    }

    #[test]
    fn test_camera_shake_stop() {
        let original = CameraShakePacket::stop();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 428).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraShakePacket::deserialize(&mut read_buf, 428).unwrap();

        assert_eq!(decoded.shake_action, CameraShakeAction::Stop);
    }
}
