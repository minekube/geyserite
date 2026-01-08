//! Animate packet for entity animations
//!
//! This packet has conditional serialization (rowing_time only for row actions)
//! and version differences (data field added in v859), so it manually implements
//! VersionedPacket rather than using the derive macro.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AnimatePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AnimatePacket.java

use bytes::{Bytes, BytesMut};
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
/// - v291: Base format (action, runtime_entity_id, [rowing_time if row action])
/// - v859: Added data field after runtime_entity_id
/// - v898: Added swing_source field (optional string, written if not None)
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
        // Action as VarInt
        buf.write_var_int(self.action.to_id());

        // Runtime entity ID as unsigned VarLong
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // v859+: data field added after runtime_entity_id
        if version >= 859 {
            buf.write_float_le(self.data);
        }

        // Conditional: rowing_time only for row actions
        if self.action.requires_rowing_time() {
            buf.write_float_le(self.rowing_time);
        }

        // v898+: swing_source field (optional - written as string if not None)
        // Note: v897 in CloudburstMC maps to v898 serializer
        if version >= 898 {
            let has_swing_source = self.swing_source != SwingSource::None;
            buf.write_bool(has_swing_source);
            if has_swing_source {
                buf.write_string(self.swing_source.name());
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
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

        // Conditional: rowing_time only for row actions
        let rowing_time = if action.requires_rowing_time() {
            buf.read_float_le()?
        } else {
            0.0
        };

        // v898+: swing_source field (optional - read as string if present)
        let swing_source = if version >= 898 {
            let has_swing_source = buf.read_bool()?;
            if has_swing_source {
                let name = buf.read_string()?;
                SwingSource::from_name(&name).unwrap_or(SwingSource::None)
            } else {
                SwingSource::None
            }
        } else {
            SwingSource::None
        };

        Ok(Self {
            action,
            runtime_entity_id,
            rowing_time,
            data,
            swing_source,
        })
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
}
