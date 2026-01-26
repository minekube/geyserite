//! Animate packet for entity animations
//!
//! This packet has conditional serialization (rowing_time only for row actions)
//! and version differences (data field added in v859), so it manually implements
//! VersionedPacket rather than using the derive macro.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AnimatePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AnimatePacket.java

use bytes::{BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Animation actions
///
/// Ported from: AnimatePacket.Action enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnimateAction {
    #[default]
    NoAction,
    SwingArm,
    WakeUp,
    CriticalHit,
    MagicCriticalHit,
    /// @deprecated v800 (1.21.80)
    RowRight,
    /// @deprecated v800 (1.21.80)
    RowLeft,
}

impl AnimateAction {
    /// Get the wire ID for this action
    pub fn to_id(self) -> i32 {
        match self {
            AnimateAction::NoAction => 0,
            AnimateAction::SwingArm => 1,
            AnimateAction::WakeUp => 3,
            AnimateAction::CriticalHit => 4,
            AnimateAction::MagicCriticalHit => 5,
            AnimateAction::RowRight => 128,
            AnimateAction::RowLeft => 129,
        }
    }

    /// Create from wire ID
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(AnimateAction::NoAction),
            1 => Some(AnimateAction::SwingArm),
            3 => Some(AnimateAction::WakeUp),
            4 => Some(AnimateAction::CriticalHit),
            5 => Some(AnimateAction::MagicCriticalHit),
            128 => Some(AnimateAction::RowRight),
            129 => Some(AnimateAction::RowLeft),
            _ => None,
        }
    }

    /// Check if this action requires rowing_time field
    fn requires_rowing_time(self) -> bool {
        matches!(self, AnimateAction::RowLeft | AnimateAction::RowRight)
    }
}

/// Swing source for arm swing animations
/// @since v897
///
/// Ported from: AnimatePacket.SwingSource enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwingSource {
    #[default]
    None,
    Build,
    Mine,
    Interact,
    Attack,
    UseItem,
    ThrowItem,
    DropItem,
    Event,
}

impl SwingSource {
    /// Get the name for this swing source
    pub fn name(&self) -> &'static str {
        match self {
            SwingSource::None => "none",
            SwingSource::Build => "build",
            SwingSource::Mine => "mine",
            SwingSource::Interact => "interact",
            SwingSource::Attack => "attack",
            SwingSource::UseItem => "useitem",
            SwingSource::ThrowItem => "throwitem",
            SwingSource::DropItem => "dropitem",
            SwingSource::Event => "event",
        }
    }

    /// Create from name
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "none" => Some(SwingSource::None),
            "build" => Some(SwingSource::Build),
            "mine" => Some(SwingSource::Mine),
            "interact" => Some(SwingSource::Interact),
            "attack" => Some(SwingSource::Attack),
            "useitem" => Some(SwingSource::UseItem),
            "throwitem" => Some(SwingSource::ThrowItem),
            "dropitem" => Some(SwingSource::DropItem),
            "event" => Some(SwingSource::Event),
            _ => None,
        }
    }
}

/// Packet ID: 44
///
/// Used to trigger entity animations like arm swings.
///
/// ## Version History
/// - v291: Base format (action as VarInt, runtime_entity_id, [rowing_time if row action])
/// - v859: Added data field after runtime_entity_id, rowing_time still conditional
/// - v898: Major format change - action as byte (u8), removed rowing_time conditional,
///         added optional swing_source field (written as string if not None)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/AnimatePacket.java
#[derive(Debug, Clone, Default)]
pub struct AnimatePacket {
    /// The animation action to perform
    pub action: AnimateAction,

    /// The runtime entity ID of the entity performing the animation
    pub runtime_entity_id: u64,

    /// Rowing time for boat animations (only serialized for RowLeft/RowRight)
    /// @deprecated since v800
    pub rowing_time: f32,

    /// Additional data for the animation
    /// @since v859
    pub data: f32,

    /// Source of the swing animation
    /// @since v897
    pub swing_source: SwingSource,
}

impl BedrockPacket for AnimatePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Animate
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for AnimatePacket {
    fn packet_id() -> u32 {
        44
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // v898+: action as single byte, different format
        if version >= 898 {
            // Action as byte (u8)
            buf.put_u8(self.action.to_id() as u8);
            // Runtime entity ID as unsigned VarLong
            buf.write_unsigned_var_long(self.runtime_entity_id);
            // Data field (always present in v859+)
            buf.write_float_le(self.data);
            // swing_source field (optional - written as string if not None)
            let has_swing_source = self.swing_source != SwingSource::None;
            buf.write_bool(has_swing_source);
            if has_swing_source {
                buf.write_string(self.swing_source.name());
            }
            // Note: rowing_time is NOT written in v898+ (removed)
        } else {
            // v291-v859: action as VarInt
            buf.write_var_int(self.action.to_id());
            // Runtime entity ID as unsigned VarLong
            buf.write_unsigned_var_long(self.runtime_entity_id);

            // v859+: data field added after runtime_entity_id
            if version >= 859 {
                buf.write_float_le(self.data);
            }

            // Conditional: rowing_time only for row actions (v291-v859 only)
            if self.action.requires_rowing_time() {
                buf.write_float_le(self.rowing_time);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // v898+: action as single byte, different format
        if version >= 898 {
            // Action as byte (u8)
            let action_id = buf.read_u8()? as i32;
            let action = AnimateAction::from_id(action_id)
                .ok_or(ProtocolError::InvalidEnumValue(action_id))?;

            let runtime_entity_id = buf.read_unsigned_var_long()?;
            let data = buf.read_float_le()?;

            // swing_source field (optional - read as string if present)
            let has_swing_source = buf.read_bool()?;
            let swing_source = if has_swing_source {
                let name = buf.read_string()?;
                SwingSource::from_name(&name).unwrap_or(SwingSource::None)
            } else {
                SwingSource::None
            };

            // Note: rowing_time is NOT read in v898+ (removed)
            Ok(Self {
                action,
                runtime_entity_id,
                rowing_time: 0.0,
                data,
                swing_source,
            })
        } else {
            // v291-v859: action as VarInt
            let action_id = buf.read_var_int()?;
            let action = AnimateAction::from_id(action_id)
                .ok_or(ProtocolError::InvalidEnumValue(action_id))?;

            let runtime_entity_id = buf.read_unsigned_var_long()?;

            // v859+: data field
            let data = if version >= 859 {
                buf.read_float_le()?
            } else {
                0.0
            };

            // Conditional: rowing_time only for row actions (v291-v859 only)
            let rowing_time = if action.requires_rowing_time() {
                buf.read_float_le()?
            } else {
                0.0
            };

            Ok(Self {
                action,
                runtime_entity_id,
                rowing_time,
                data,
                swing_source: SwingSource::None,
            })
        }
    }
}

impl AnimatePacket {
    /// Create a swing arm animation
    pub fn swing_arm(runtime_entity_id: u64) -> Self {
        Self {
            action: AnimateAction::SwingArm,
            runtime_entity_id,
            ..Default::default()
        }
    }

    /// Create a critical hit animation
    pub fn critical_hit(runtime_entity_id: u64) -> Self {
        Self {
            action: AnimateAction::CriticalHit,
            runtime_entity_id,
            ..Default::default()
        }
    }

    /// Create a magic critical hit animation
    pub fn magic_critical_hit(runtime_entity_id: u64) -> Self {
        Self {
            action: AnimateAction::MagicCriticalHit,
            runtime_entity_id,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_swing_roundtrip_v291() {
        let original = AnimatePacket::swing_arm(12345);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AnimatePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.action, AnimateAction::SwingArm);
        assert_eq!(decoded.runtime_entity_id, 12345);
    }

    #[test]
    fn test_row_roundtrip_v291() {
        let mut original = AnimatePacket::default();
        original.action = AnimateAction::RowRight;
        original.runtime_entity_id = 999;
        original.rowing_time = 1.5;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AnimatePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.action, AnimateAction::RowRight);
        assert_eq!(decoded.runtime_entity_id, 999);
        assert!((decoded.rowing_time - 1.5).abs() < f32::EPSILON);
    }

    #[test]
    fn test_v859_adds_data_field() {
        let mut original = AnimatePacket::swing_arm(12345);
        original.data = 2.5;

        // v859 includes data field
        let mut buf_v859 = BytesMut::new();
        original.serialize(&mut buf_v859, 859).unwrap();

        // v291 does not include data field
        let mut buf_v291 = BytesMut::new();
        original.serialize(&mut buf_v291, 291).unwrap();

        // v859 should have more bytes (float = 4 bytes)
        assert_eq!(buf_v859.len(), buf_v291.len() + 4);

        // Roundtrip v859
        let mut read_buf = buf_v859.freeze();
        let decoded = AnimatePacket::deserialize(&mut read_buf, 859).unwrap();
        assert!((decoded.data - 2.5).abs() < f32::EPSILON);
    }

    #[test]
    fn test_v859_row_with_data() {
        let mut original = AnimatePacket::default();
        original.action = AnimateAction::RowRight;
        original.runtime_entity_id = 999;
        original.data = 1.0;
        original.rowing_time = 1.5;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 859).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AnimatePacket::deserialize(&mut read_buf, 859).unwrap();

        assert_eq!(decoded.action, AnimateAction::RowRight);
        assert_eq!(decoded.runtime_entity_id, 999);
        assert!((decoded.data - 1.0).abs() < f32::EPSILON);
        assert!((decoded.rowing_time - 1.5).abs() < f32::EPSILON);
    }

    #[test]
    fn test_v898_swing_source() {
        let mut original = AnimatePacket::swing_arm(12345);
        original.swing_source = SwingSource::Attack;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AnimatePacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.action, AnimateAction::SwingArm);
        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.swing_source, SwingSource::Attack);
    }

    #[test]
    fn test_v898_swing_source_none() {
        let original = AnimatePacket::swing_arm(12345);
        // swing_source defaults to None

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AnimatePacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.action, AnimateAction::SwingArm);
        assert_eq!(decoded.swing_source, SwingSource::None);
    }

    #[test]
    fn test_v898_uses_byte_for_action() {
        // v898 uses a single byte for action, not VarInt
        let original = AnimatePacket::swing_arm(1);
        original.data; // data is 0.0

        let mut buf_v898 = BytesMut::new();
        original.serialize(&mut buf_v898, 898).unwrap();

        let mut buf_v859 = BytesMut::new();
        original.serialize(&mut buf_v859, 859).unwrap();

        // v898 first byte should be the action directly (1 = SwingArm)
        assert_eq!(buf_v898[0], 1);

        // v859 uses VarInt for action (also 1, but format is different for larger values)
        // For action=1, VarInt is also 1 byte, so check the structure:
        // v898: action(1) + varlong(1) + float(4) + bool(1) = at least 7 bytes
        // v859: varint(1) + varlong(1) + float(4) = at least 6 bytes (but may have rowing_time)
        // The key difference is that v898 has the optional swing_source bool at the end
        assert!(buf_v898.len() >= 7); // action + varlong + float + bool
    }

    #[test]
    fn test_v898_no_rowing_time() {
        // v898 does NOT write rowing_time even for row actions
        let mut original = AnimatePacket::default();
        original.action = AnimateAction::RowRight;
        original.runtime_entity_id = 1;
        original.rowing_time = 99.0; // This should be ignored in v898

        let mut buf_v898 = BytesMut::new();
        original.serialize(&mut buf_v898, 898).unwrap();

        let mut buf_v859 = BytesMut::new();
        original.serialize(&mut buf_v859, 859).unwrap();

        // v859 writes rowing_time (4 bytes) for row actions
        // v898 does NOT write rowing_time, but has swing_source bool (1 byte)
        // v859: varint(action) + varlong + float(data) + float(rowing_time)
        // v898: byte(action) + varlong + float(data) + bool(swing_source)
        // So v898 should be smaller (1 byte action vs varint, no 4-byte rowing_time, just 1 byte bool)

        // Roundtrip v898 - rowing_time should be 0 (not serialized/deserialized)
        let mut read_buf = buf_v898.freeze();
        let decoded = AnimatePacket::deserialize(&mut read_buf, 898).unwrap();
        assert_eq!(decoded.action, AnimateAction::RowRight);
        assert!((decoded.rowing_time - 0.0).abs() < f32::EPSILON); // NOT 99.0
    }
}
