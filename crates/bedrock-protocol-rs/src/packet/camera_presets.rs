//! Camera presets packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraPresetsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraPresetsPacket.java
//!
//! Serializers: v575 (NBT), v618, v712, v729, v748, v766, v776, v800, v818
//!
//! Packet ID: 198 (since v575)
//!
//! Tier 2 packet: Many version-specific optional fields.
//!
//! Version History:
//! - v575: NBT format (not implemented)
//! - v618: Basic binary format with identifier, parentPreset, pos, pitch, yaw, listener, playEffect
//! - v712: Adds viewOffset, radius
//! - v729: Adds rotationSpeed, snapToTarget, entityOffset
//! - v766: Adds horizontalRotationLimit, verticalRotationLimit, continueTargeting, blockListeningRadius, minYawLimit, maxYawLimit
//! - v776: Adds alignTargetAndCameraForward, aimAssistPreset
//! - v800: Adds controlScheme
//! - v818: Removes alignTargetAndCameraForward

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Camera audio listener type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CameraAudioListener {
    #[default]
    Camera = 0,
    Player = 1,
}

impl CameraAudioListener {
    pub fn from_ordinal(ordinal: u8) -> Self {
        match ordinal {
            0 => Self::Camera,
            1 => Self::Player,
            _ => Self::Camera,
        }
    }

    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

/// Control scheme type for camera movement
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/ControlScheme.java
/// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/ControlScheme.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ControlScheme {
    /// Locked player-relative strafing movement
    #[default]
    LockedPlayerRelativeStrafe = 0,
    /// Camera-relative movement
    CameraRelative = 1,
    /// Camera-relative strafing movement
    CameraRelativeStrafe = 2,
    /// Player-relative movement
    PlayerRelative = 3,
    /// Player-relative strafing movement
    PlayerRelativeStrafe = 4,
}

impl ControlScheme {
    pub fn from_ordinal(ordinal: u8) -> Self {
        match ordinal {
            0 => Self::LockedPlayerRelativeStrafe,
            1 => Self::CameraRelative,
            2 => Self::CameraRelativeStrafe,
            3 => Self::PlayerRelative,
            4 => Self::PlayerRelativeStrafe,
            _ => Self::LockedPlayerRelativeStrafe,
        }
    }

    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

/// Camera aim assist preset data (v776+)
#[derive(Debug, Clone, Default)]
pub struct CameraAimAssistPreset {
    pub identifier: Option<String>,
    pub target_mode: Option<i32>,
    pub angle: Option<[f32; 2]>,
    pub distance: Option<f32>,
}

/// Camera preset definition
#[derive(Debug, Clone, Default)]
pub struct CameraPreset {
    /// Preset identifier
    pub identifier: String,
    /// Parent preset to inherit from
    pub parent_preset: String,
    /// Camera position (x, y, z)
    pub pos: Option<[f32; 3]>,
    /// Pitch rotation
    pub pitch: Option<f32>,
    /// Yaw rotation
    pub yaw: Option<f32>,
    /// Audio listener type
    pub listener: Option<CameraAudioListener>,
    /// Play camera effects
    pub play_effect: Option<bool>,
    /// View offset (v712+)
    pub view_offset: Option<[f32; 2]>,
    /// Camera radius (v712+)
    pub radius: Option<f32>,
    /// Rotation speed (v729+)
    pub rotation_speed: Option<f32>,
    /// Snap to target (v729+)
    pub snap_to_target: Option<bool>,
    /// Entity offset (v729+)
    pub entity_offset: Option<[f32; 3]>,
    /// Horizontal rotation limit (v766+)
    pub horizontal_rotation_limit: Option<[f32; 2]>,
    /// Vertical rotation limit (v766+)
    pub vertical_rotation_limit: Option<[f32; 2]>,
    /// Continue targeting (v766+)
    pub continue_targeting: Option<bool>,
    /// Block listening radius (v766+)
    pub block_listening_radius: Option<f32>,
    /// Minimum yaw limit (v766+)
    pub min_yaw_limit: Option<f32>,
    /// Maximum yaw limit (v766+)
    pub max_yaw_limit: Option<f32>,
    /// Align target and camera forward (v776+)
    pub align_target_and_camera_forward: Option<bool>,
    /// Aim assist preset (v776+)
    pub aim_assist_preset: Option<CameraAimAssistPreset>,
    /// Control scheme (v818+)
    pub control_scheme: Option<ControlScheme>,
}

impl CameraPreset {
    /// Create a new preset with identifier
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            ..Default::default()
        }
    }
}

/// Packet ID: 198
///
/// Sent to define available camera presets.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraPresetsPacket.java
#[derive(Debug, Clone, Default)]
pub struct CameraPresetsPacket {
    /// List of camera presets
    pub presets: Vec<CameraPreset>,
}

impl CameraPresetsPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 198;

    /// Create a new empty CameraPresetsPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with presets
    pub fn with_presets(presets: Vec<CameraPreset>) -> Self {
        Self { presets }
    }
}

impl BedrockPacket for CameraPresetsPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // CameraPresets not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for CameraPresetsPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version < 618 {
            return Err(ProtocolError::SerializeError(
                "CameraPresetsPacket v575 NBT format not supported".into()
            ));
        }

        buf.write_unsigned_var_int(self.presets.len() as u32);
        for preset in &self.presets {
            write_preset(buf, preset, version)?;
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version < 618 {
            return Err(ProtocolError::DeserializeError(
                "CameraPresetsPacket v575 NBT format not supported".into()
            ));
        }

        let count = buf.read_unsigned_var_int()? as usize;
        let mut presets = Vec::with_capacity(count);

        for _ in 0..count {
            presets.push(read_preset(buf, version)?);
        }

        Ok(Self { presets })
    }
}

// Helper functions for optional fields

fn write_optional_f32(buf: &mut BytesMut, opt: &Option<f32>) {
    if let Some(val) = opt {
        buf.put_u8(1);
        buf.put_f32_le(*val);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_f32(buf: &mut Bytes) -> Result<Option<f32>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Some(buf.get_f32_le()))
    } else {
        Ok(None)
    }
}

fn write_optional_bool(buf: &mut BytesMut, opt: &Option<bool>) {
    if let Some(val) = opt {
        buf.put_u8(1);
        buf.put_u8(if *val { 1 } else { 0 });
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_bool(buf: &mut Bytes) -> Result<Option<bool>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Some(buf.get_u8() != 0))
    } else {
        Ok(None)
    }
}

fn write_optional_vec2(buf: &mut BytesMut, opt: &Option<[f32; 2]>) {
    if let Some(v) = opt {
        buf.put_u8(1);
        buf.put_f32_le(v[0]);
        buf.put_f32_le(v[1]);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_vec2(buf: &mut Bytes) -> Result<Option<[f32; 2]>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Some([buf.get_f32_le(), buf.get_f32_le()]))
    } else {
        Ok(None)
    }
}

fn write_optional_vec3(buf: &mut BytesMut, opt: &Option<[f32; 3]>) {
    if let Some(v) = opt {
        buf.put_u8(1);
        buf.put_f32_le(v[0]);
        buf.put_f32_le(v[1]);
        buf.put_f32_le(v[2]);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_vec3(buf: &mut Bytes) -> Result<Option<[f32; 3]>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Some([buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le()]))
    } else {
        Ok(None)
    }
}

fn write_optional_listener(buf: &mut BytesMut, opt: &Option<CameraAudioListener>) {
    if let Some(val) = opt {
        buf.put_u8(1);
        buf.put_u8(val.ordinal());
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_listener(buf: &mut Bytes) -> Result<Option<CameraAudioListener>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Some(CameraAudioListener::from_ordinal(buf.get_u8())))
    } else {
        Ok(None)
    }
}

fn write_optional_string(buf: &mut BytesMut, opt: &Option<String>) {
    if let Some(val) = opt {
        buf.put_u8(1);
        buf.write_string(val);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_string(buf: &mut Bytes) -> Result<Option<String>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        Ok(Some(buf.read_string()?))
    } else {
        Ok(None)
    }
}

fn write_optional_i32(buf: &mut BytesMut, opt: &Option<i32>) {
    if let Some(val) = opt {
        buf.put_u8(1);
        buf.put_i32_le(*val);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional_i32(buf: &mut Bytes) -> Result<Option<i32>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Some(buf.get_i32_le()))
    } else {
        Ok(None)
    }
}

fn write_preset(buf: &mut BytesMut, preset: &CameraPreset, version: i32) -> Result<(), ProtocolError> {
    buf.write_string(&preset.identifier);
    buf.write_string(&preset.parent_preset);

    // Position as 3 separate optional floats
    if let Some(pos) = &preset.pos {
        buf.put_u8(1);
        buf.put_f32_le(pos[0]);
        buf.put_u8(1);
        buf.put_f32_le(pos[1]);
        buf.put_u8(1);
        buf.put_f32_le(pos[2]);
    } else {
        buf.put_u8(0);
        buf.put_u8(0);
        buf.put_u8(0);
    }

    write_optional_f32(buf, &preset.pitch);
    write_optional_f32(buf, &preset.yaw);

    // v729+: rotationSpeed, snapToTarget before viewOffset
    if version >= 729 {
        write_optional_f32(buf, &preset.rotation_speed);
        write_optional_bool(buf, &preset.snap_to_target);
    }

    // v766+: Additional rotation limits
    if version >= 766 {
        write_optional_vec2(buf, &preset.horizontal_rotation_limit);
        write_optional_vec2(buf, &preset.vertical_rotation_limit);
        write_optional_bool(buf, &preset.continue_targeting);
        write_optional_f32(buf, &preset.block_listening_radius);
    }

    // v712+: viewOffset
    if version >= 712 {
        write_optional_vec2(buf, &preset.view_offset);
    }

    // v729+: entityOffset
    if version >= 729 {
        write_optional_vec3(buf, &preset.entity_offset);
    }

    // v712+: radius
    if version >= 712 {
        write_optional_f32(buf, &preset.radius);
    }

    // v766+: yaw limits
    if version >= 766 {
        write_optional_f32(buf, &preset.min_yaw_limit);
        write_optional_f32(buf, &preset.max_yaw_limit);
    }

    write_optional_listener(buf, &preset.listener);
    write_optional_bool(buf, &preset.play_effect);

    // v776+: alignTargetAndCameraForward (removed in v818), aimAssistPreset
    if version >= 776 {
        // alignTargetAndCameraForward was removed in v818
        if version < 818 {
            write_optional_bool(buf, &preset.align_target_and_camera_forward);
        }
        write_aim_assist(buf, &preset.aim_assist_preset)?;
    }

    // v800+: controlScheme
    if version >= 800 {
        if let Some(scheme) = &preset.control_scheme {
            buf.put_u8(1);
            buf.put_u8(scheme.ordinal());
        } else {
            buf.put_u8(0);
        }
    }

    Ok(())
}

fn read_preset(buf: &mut Bytes, version: i32) -> Result<CameraPreset, ProtocolError> {
    let identifier = buf.read_string()?;
    let parent_preset = buf.read_string()?;

    // Position as 3 separate optional floats
    let x = read_optional_f32(buf)?;
    let y = read_optional_f32(buf)?;
    let z = read_optional_f32(buf)?;
    let pos = match (x, y, z) {
        (Some(x), Some(y), Some(z)) => Some([x, y, z]),
        _ => None,
    };

    let pitch = read_optional_f32(buf)?;
    let yaw = read_optional_f32(buf)?;

    // v729+: rotationSpeed, snapToTarget
    let (rotation_speed, snap_to_target) = if version >= 729 {
        (read_optional_f32(buf)?, read_optional_bool(buf)?)
    } else {
        (None, None)
    };

    // v766+: Additional rotation limits
    let (horizontal_rotation_limit, vertical_rotation_limit, continue_targeting, block_listening_radius) =
        if version >= 766 {
            (
                read_optional_vec2(buf)?,
                read_optional_vec2(buf)?,
                read_optional_bool(buf)?,
                read_optional_f32(buf)?,
            )
        } else {
            (None, None, None, None)
        };

    // v712+: viewOffset
    let view_offset = if version >= 712 {
        read_optional_vec2(buf)?
    } else {
        None
    };

    // v729+: entityOffset
    let entity_offset = if version >= 729 {
        read_optional_vec3(buf)?
    } else {
        None
    };

    // v712+: radius
    let radius = if version >= 712 {
        read_optional_f32(buf)?
    } else {
        None
    };

    // v766+: yaw limits
    let (min_yaw_limit, max_yaw_limit) = if version >= 766 {
        (read_optional_f32(buf)?, read_optional_f32(buf)?)
    } else {
        (None, None)
    };

    let listener = read_optional_listener(buf)?;
    let play_effect = read_optional_bool(buf)?;

    // v776+: alignTargetAndCameraForward (removed in v818), aimAssistPreset
    let (align_target_and_camera_forward, aim_assist_preset) = if version >= 776 {
        // alignTargetAndCameraForward was removed in v818
        let align = if version < 818 {
            read_optional_bool(buf)?
        } else {
            None
        };
        (align, read_aim_assist(buf)?)
    } else {
        (None, None)
    };

    // v800+: controlScheme
    let control_scheme = if version >= 800 {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        if buf.get_u8() != 0 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            Some(ControlScheme::from_ordinal(buf.get_u8()))
        } else {
            None
        }
    } else {
        None
    };

    Ok(CameraPreset {
        identifier,
        parent_preset,
        pos,
        pitch,
        yaw,
        listener,
        play_effect,
        view_offset,
        radius,
        rotation_speed,
        snap_to_target,
        entity_offset,
        horizontal_rotation_limit,
        vertical_rotation_limit,
        continue_targeting,
        block_listening_radius,
        min_yaw_limit,
        max_yaw_limit,
        align_target_and_camera_forward,
        aim_assist_preset,
        control_scheme,
    })
}

fn write_aim_assist(buf: &mut BytesMut, opt: &Option<CameraAimAssistPreset>) -> Result<(), ProtocolError> {
    if let Some(aim) = opt {
        buf.put_u8(1);
        write_optional_string(buf, &aim.identifier);
        write_optional_i32(buf, &aim.target_mode);
        write_optional_vec2(buf, &aim.angle);
        write_optional_f32(buf, &aim.distance);
    } else {
        buf.put_u8(0);
    }
    Ok(())
}

fn read_aim_assist(buf: &mut Bytes) -> Result<Option<CameraAimAssistPreset>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        Ok(Some(CameraAimAssistPreset {
            identifier: read_optional_string(buf)?,
            target_mode: read_optional_i32(buf)?,
            angle: read_optional_vec2(buf)?,
            distance: read_optional_f32(buf)?,
        }))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v618_empty() {
        let packet = CameraPresetsPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 618).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraPresetsPacket::deserialize(&mut read_buf, 618).unwrap();

        assert!(decoded.presets.is_empty());
    }

    #[test]
    fn test_roundtrip_v618_basic() {
        let packet = CameraPresetsPacket::with_presets(vec![
            CameraPreset {
                identifier: "minecraft:free".into(),
                parent_preset: "".into(),
                pos: Some([0.0, 64.0, 0.0]),
                pitch: Some(45.0),
                yaw: Some(90.0),
                listener: Some(CameraAudioListener::Camera),
                play_effect: Some(true),
                ..Default::default()
            },
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 618).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraPresetsPacket::deserialize(&mut read_buf, 618).unwrap();

        assert_eq!(decoded.presets.len(), 1);
        assert_eq!(decoded.presets[0].identifier, "minecraft:free");
        assert_eq!(decoded.presets[0].pos, Some([0.0, 64.0, 0.0]));
        assert_eq!(decoded.presets[0].pitch, Some(45.0));
    }

    #[test]
    fn test_roundtrip_v712_with_view_offset() {
        let packet = CameraPresetsPacket::with_presets(vec![
            CameraPreset {
                identifier: "test".into(),
                parent_preset: "base".into(),
                view_offset: Some([0.5, 0.5]),
                radius: Some(10.0),
                ..Default::default()
            },
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraPresetsPacket::deserialize(&mut read_buf, 712).unwrap();

        assert_eq!(decoded.presets[0].view_offset, Some([0.5, 0.5]));
        assert_eq!(decoded.presets[0].radius, Some(10.0));
    }

    #[test]
    fn test_roundtrip_v729_with_rotation() {
        let packet = CameraPresetsPacket::with_presets(vec![
            CameraPreset {
                identifier: "rotating".into(),
                parent_preset: "".into(),
                rotation_speed: Some(2.0),
                snap_to_target: Some(true),
                entity_offset: Some([0.0, 1.5, 0.0]),
                ..Default::default()
            },
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 729).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraPresetsPacket::deserialize(&mut read_buf, 729).unwrap();

        assert_eq!(decoded.presets[0].rotation_speed, Some(2.0));
        assert_eq!(decoded.presets[0].snap_to_target, Some(true));
        assert_eq!(decoded.presets[0].entity_offset, Some([0.0, 1.5, 0.0]));
    }

    #[test]
    fn test_roundtrip_v776_with_aim_assist() {
        let packet = CameraPresetsPacket::with_presets(vec![
            CameraPreset {
                identifier: "aim".into(),
                parent_preset: "".into(),
                align_target_and_camera_forward: Some(true),
                aim_assist_preset: Some(CameraAimAssistPreset {
                    identifier: Some("default".into()),
                    target_mode: Some(1),
                    angle: Some([30.0, 60.0]),
                    distance: Some(100.0),
                }),
                ..Default::default()
            },
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 776).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraPresetsPacket::deserialize(&mut read_buf, 776).unwrap();

        assert_eq!(decoded.presets[0].align_target_and_camera_forward, Some(true));
        let aim = decoded.presets[0].aim_assist_preset.as_ref().unwrap();
        assert_eq!(aim.identifier, Some("default".into()));
        assert_eq!(aim.distance, Some(100.0));
    }

    #[test]
    fn test_roundtrip_v800_with_control_scheme() {
        // v800 adds controlScheme field
        let packet = CameraPresetsPacket::with_presets(vec![
            CameraPreset {
                identifier: "first_person".into(),
                parent_preset: "".into(),
                control_scheme: Some(ControlScheme::CameraRelative),
                align_target_and_camera_forward: Some(true),
                ..Default::default()
            },
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 800).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraPresetsPacket::deserialize(&mut read_buf, 800).unwrap();

        // v800 should have both alignTargetAndCameraForward and controlScheme
        assert_eq!(decoded.presets[0].align_target_and_camera_forward, Some(true));
        assert_eq!(decoded.presets[0].control_scheme, Some(ControlScheme::CameraRelative));
    }

    #[test]
    fn test_roundtrip_v818_removes_align_target() {
        // v818 removes alignTargetAndCameraForward but keeps controlScheme
        let packet = CameraPresetsPacket::with_presets(vec![
            CameraPreset {
                identifier: "first_person".into(),
                parent_preset: "".into(),
                control_scheme: Some(ControlScheme::CameraRelative),
                align_target_and_camera_forward: Some(true), // should not be serialized
                ..Default::default()
            },
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 818).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraPresetsPacket::deserialize(&mut read_buf, 818).unwrap();

        // v818 should have controlScheme but NOT alignTargetAndCameraForward
        assert_eq!(decoded.presets[0].align_target_and_camera_forward, None);
        assert_eq!(decoded.presets[0].control_scheme, Some(ControlScheme::CameraRelative));
    }

    #[test]
    fn test_multiple_presets() {
        let packet = CameraPresetsPacket::with_presets(vec![
            CameraPreset::new("preset_a"),
            CameraPreset::new("preset_b"),
            CameraPreset::new("preset_c"),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 618).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraPresetsPacket::deserialize(&mut read_buf, 618).unwrap();

        assert_eq!(decoded.presets.len(), 3);
        assert_eq!(decoded.presets[0].identifier, "preset_a");
        assert_eq!(decoded.presets[1].identifier, "preset_b");
        assert_eq!(decoded.presets[2].identifier, "preset_c");
    }

    #[test]
    fn test_v575_not_supported() {
        let packet = CameraPresetsPacket::new();
        let mut buf = BytesMut::new();
        let result = packet.serialize(&mut buf, 575);
        assert!(result.is_err());
    }
}
