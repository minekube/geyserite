//! Interact packet
//!
//! Sent by the client when the player interacts with an entity (e.g., attacking, opening
//! inventory, mouseover, etc.).
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/InteractPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/InteractPacket.java
//!
//! Serializers:
//! - v291: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/InteractSerializer_v291.java
//! - v898: org/cloudburstmc/protocol/bedrock/codec/v898/serializer/InteractSerializer_v898.java
//!
//! Packet ID: 33

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite, Vector3f};

/// Interact action types
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/InteractPacket.java (Action enum)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum InteractAction {
    #[default]
    None = 0,
    Interact = 1,
    Damage = 2,
    LeaveVehicle = 3,
    Mouseover = 4,
    NpcOpen = 5,
    OpenInventory = 6,
}

impl InteractAction {
    /// Convert from u8 to InteractAction
    pub fn from_u8(value: u8) -> Result<Self, ProtocolError> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Interact),
            2 => Ok(Self::Damage),
            3 => Ok(Self::LeaveVehicle),
            4 => Ok(Self::Mouseover),
            5 => Ok(Self::NpcOpen),
            6 => Ok(Self::OpenInventory),
            _ => Err(ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// Packet ID: 33
///
/// Sent by the client when the player interacts with an entity.
///
/// ## Version History
/// - v291: mousePosition only serialized when action == MOUSEOVER
/// - v898: mousePosition is always optional (boolean presence flag + Vec3f)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/InteractPacket.java
#[derive(Debug, Clone, Default)]
pub struct InteractPacket {
    /// The type of interaction
    pub action: InteractAction,

    /// Runtime entity ID of the target entity
    pub runtime_entity_id: u64,

    /// Mouse position for MOUSEOVER actions (v291) or optional position (v898+)
    pub mouse_position: Option<Vector3f>,
}

impl BedrockPacket for InteractPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Interact
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for InteractPacket {
    fn packet_id() -> u32 {
        33
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Write action as u8
        buf.put_u8(self.action as u8);

        // Write runtime entity ID as unsigned VarLong
        buf.write_unsigned_var_long(self.runtime_entity_id);

        if version >= 898 {
            // v898+: Optional mouse position with boolean presence flag
            // writeOptionalNull: writes true + data if Some, writes false if None
            match &self.mouse_position {
                Some(pos) => {
                    buf.put_u8(1); // true - present
                    pos.serialize(buf);
                }
                None => {
                    buf.put_u8(0); // false - not present
                }
            }
        } else {
            // v291-v897: Only write mouse position if action is MOUSEOVER
            if self.action == InteractAction::Mouseover {
                if let Some(pos) = &self.mouse_position {
                    pos.serialize(buf);
                } else {
                    // Default to zero if not provided
                    Vector3f::ZERO.serialize(buf);
                }
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }

        // Read action as u8
        let action = InteractAction::from_u8(buf.get_u8())?;

        // Read runtime entity ID as unsigned VarLong
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        let mouse_position = if version >= 898 {
            // v898+: Read optional mouse position (boolean presence flag + Vec3f)
            // readOptional: reads boolean, if true reads data, otherwise returns emptyValue (null)
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            if buf.get_u8() != 0 {
                Some(Vector3f::deserialize(buf)?)
            } else {
                None
            }
        } else {
            // v291-v897: Only read mouse position if action is MOUSEOVER
            if action == InteractAction::Mouseover {
                Some(Vector3f::deserialize(buf)?)
            } else {
                None
            }
        };

        Ok(Self {
            action,
            runtime_entity_id,
            mouse_position,
        })
    }
}

impl InteractPacket {
    /// Create a new interact packet
    pub fn new(action: InteractAction, runtime_entity_id: u64) -> Self {
        Self {
            action,
            runtime_entity_id,
            mouse_position: None,
        }
    }

    /// Create a mouseover packet with position
    pub fn mouseover(runtime_entity_id: u64, position: Vector3f) -> Self {
        Self {
            action: InteractAction::Mouseover,
            runtime_entity_id,
            mouse_position: Some(position),
        }
    }

    /// Create a leave vehicle packet
    pub fn leave_vehicle(runtime_entity_id: u64) -> Self {
        Self {
            action: InteractAction::LeaveVehicle,
            runtime_entity_id,
            mouse_position: None,
        }
    }

    /// Create an open inventory packet
    pub fn open_inventory(runtime_entity_id: u64) -> Self {
        Self {
            action: InteractAction::OpenInventory,
            runtime_entity_id,
            mouse_position: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_interact_roundtrip_v291_mouseover() {
        let original = InteractPacket::mouseover(12345, Vector3f::new(1.0, 2.0, 3.0));

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InteractPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.action, InteractAction::Mouseover);
        assert_eq!(decoded.runtime_entity_id, 12345);
        assert!(decoded.mouse_position.is_some());
        let pos = decoded.mouse_position.unwrap();
        assert!((pos.x - 1.0).abs() < 0.001);
        assert!((pos.y - 2.0).abs() < 0.001);
        assert!((pos.z - 3.0).abs() < 0.001);
    }

    #[test]
    fn test_interact_roundtrip_v291_non_mouseover() {
        let original = InteractPacket::leave_vehicle(9999);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InteractPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.action, InteractAction::LeaveVehicle);
        assert_eq!(decoded.runtime_entity_id, 9999);
        // For non-MOUSEOVER in v291, no position is written or read
        assert!(decoded.mouse_position.is_none());
    }

    #[test]
    fn test_interact_roundtrip_v898_with_position() {
        let original = InteractPacket {
            action: InteractAction::Interact,
            runtime_entity_id: 5555,
            mouse_position: Some(Vector3f::new(10.0, 20.0, 30.0)),
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InteractPacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.action, InteractAction::Interact);
        assert_eq!(decoded.runtime_entity_id, 5555);
        assert!(decoded.mouse_position.is_some());
        let pos = decoded.mouse_position.unwrap();
        assert!((pos.x - 10.0).abs() < 0.001);
        assert!((pos.y - 20.0).abs() < 0.001);
        assert!((pos.z - 30.0).abs() < 0.001);
    }

    #[test]
    fn test_interact_roundtrip_v898_without_position() {
        let original = InteractPacket::new(InteractAction::OpenInventory, 7777);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InteractPacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.action, InteractAction::OpenInventory);
        assert_eq!(decoded.runtime_entity_id, 7777);
        // In v898, mouse_position is optional for any action
        assert!(decoded.mouse_position.is_none());
    }

    #[test]
    fn test_interact_action_conversion() {
        assert_eq!(InteractAction::from_u8(0).unwrap(), InteractAction::None);
        assert_eq!(
            InteractAction::from_u8(1).unwrap(),
            InteractAction::Interact
        );
        assert_eq!(InteractAction::from_u8(2).unwrap(), InteractAction::Damage);
        assert_eq!(
            InteractAction::from_u8(3).unwrap(),
            InteractAction::LeaveVehicle
        );
        assert_eq!(
            InteractAction::from_u8(4).unwrap(),
            InteractAction::Mouseover
        );
        assert_eq!(InteractAction::from_u8(5).unwrap(), InteractAction::NpcOpen);
        assert_eq!(
            InteractAction::from_u8(6).unwrap(),
            InteractAction::OpenInventory
        );
        assert!(InteractAction::from_u8(7).is_err());
    }
}
