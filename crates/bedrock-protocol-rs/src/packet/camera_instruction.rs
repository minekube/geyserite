//! Camera instruction packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraInstructionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraInstructionPacket.java
//!
//! Serializers: v575 (NBT), v618, v712, v748, v818, v827, v859
//!
//! Packet ID: 300 (since v575)
//!
//! Tier 2 packet: Many version-specific fields with optional encoding.
//!
//! Version History:
//! - v575: NBT format (not implemented - complex)
//! - v618: Binary format with setInstruction, clear, fadeInstruction
//! - v712: Adds viewOffset to set, targetInstruction, removeTarget
//! - v748: Adds entityOffset to set
//! - v818: Adds removeIgnoreStartingValues to set
//! - v827: Adds fovInstruction
//! - v859: Adds splineInstruction, attachInstruction, detachFromEntity

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Camera easing type
///
/// Ported from: CameraEase.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CameraEase {
    #[default]
    Linear = 0,
    Spring = 1,
    EaseInSine = 2,
    EaseOutSine = 3,
    EaseInOutSine = 4,
    EaseInQuad = 5,
    EaseOutQuad = 6,
    EaseInOutQuad = 7,
    EaseInCubic = 8,
    EaseOutCubic = 9,
    EaseInOutCubic = 10,
    EaseInQuart = 11,
    EaseOutQuart = 12,
    EaseInOutQuart = 13,
    EaseInQuint = 14,
    EaseOutQuint = 15,
    EaseInOutQuint = 16,
    EaseInExpo = 17,
    EaseOutExpo = 18,
    EaseInOutExpo = 19,
    EaseInCirc = 20,
    EaseOutCirc = 21,
    EaseInOutCirc = 22,
    EaseInBack = 23,
    EaseOutBack = 24,
    EaseInOutBack = 25,
    EaseInElastic = 26,
    EaseOutElastic = 27,
    EaseInOutElastic = 28,
    EaseInBounce = 29,
    EaseOutBounce = 30,
    EaseInOutBounce = 31,
}

impl CameraEase {
    pub fn serialize_name(self) -> &'static str {
        const NAMES: [&str; 32] = [
            "linear", "spring", "in_sine", "out_sine", "in_out_sine", "in_quad",
            "out_quad", "in_out_quad", "in_cubic", "out_cubic", "in_out_cubic",
            "in_quart", "out_quart", "in_out_quart", "in_quint", "out_quint",
            "in_out_quint", "in_expo", "out_expo", "in_out_expo", "in_circ",
            "out_circ", "in_out_circ", "in_back", "out_back", "in_out_back",
            "in_elastic", "out_elastic", "in_out_elastic", "in_bounce", "out_bounce",
            "in_out_bounce",
        ];
        NAMES[self as usize]
    }

    pub fn from_serialize_name(name: &str) -> Option<Self> {
        (0..32)
            .map(Self::from_ordinal)
            .find(|ease| ease.serialize_name() == name)
    }

    pub fn from_ordinal(ordinal: u8) -> Self {
        match ordinal {
            0 => Self::Linear,
            1 => Self::Spring,
            2 => Self::EaseInSine,
            3 => Self::EaseOutSine,
            4 => Self::EaseInOutSine,
            5 => Self::EaseInQuad,
            6 => Self::EaseOutQuad,
            7 => Self::EaseInOutQuad,
            8 => Self::EaseInCubic,
            9 => Self::EaseOutCubic,
            10 => Self::EaseInOutCubic,
            11 => Self::EaseInQuart,
            12 => Self::EaseOutQuart,
            13 => Self::EaseInOutQuart,
            14 => Self::EaseInQuint,
            15 => Self::EaseOutQuint,
            16 => Self::EaseInOutQuint,
            17 => Self::EaseInExpo,
            18 => Self::EaseOutExpo,
            19 => Self::EaseInOutExpo,
            20 => Self::EaseInCirc,
            21 => Self::EaseOutCirc,
            22 => Self::EaseInOutCirc,
            23 => Self::EaseInBack,
            24 => Self::EaseOutBack,
            25 => Self::EaseInOutBack,
            26 => Self::EaseInElastic,
            27 => Self::EaseOutElastic,
            28 => Self::EaseInOutElastic,
            29 => Self::EaseInBounce,
            30 => Self::EaseOutBounce,
            31 => Self::EaseInOutBounce,
            _ => Self::Linear,
        }
    }

    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

/// Camera spline type (v859+)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CameraSplineType {
    #[default]
    Hermite = 0,
    CatmullRom = 1,
    Bezier = 2,
}

impl CameraSplineType {
    pub fn from_ordinal(ordinal: u8) -> Self {
        match ordinal {
            0 => Self::Hermite,
            1 => Self::CatmullRom,
            2 => Self::Bezier,
            _ => Self::Hermite,
        }
    }

    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

/// Ease data for camera transitions
#[derive(Debug, Clone, Default)]
pub struct CameraEaseData {
    pub ease_type: CameraEase,
    pub time: f32,
}

/// Camera set instruction
#[derive(Debug, Clone, Default)]
pub struct CameraSetInstruction {
    /// Camera preset runtime ID
    pub preset_id: i32,
    /// Easing configuration
    pub ease: Option<CameraEaseData>,
    /// Camera position (x, y, z)
    pub pos: Option<[f32; 3]>,
    /// Camera rotation (pitch, yaw)
    pub rot: Option<[f32; 2]>,
    /// Look-at position (v618+)
    pub facing: Option<[f32; 3]>,
    /// View offset (v712+)
    pub view_offset: Option<[f32; 2]>,
    /// Entity offset (v748+)
    pub entity_offset: Option<[f32; 3]>,
    /// Default preset flag
    pub default_preset: Option<bool>,
    /// Remove ignore starting values (v818+)
    pub remove_ignore_starting_values: bool,
}

/// Fade time data
#[derive(Debug, Clone, Default)]
pub struct CameraFadeTimeData {
    pub fade_in_time: f32,
    pub wait_time: f32,
    pub fade_out_time: f32,
}

/// Fade color (RGB floats 0-1)
#[derive(Debug, Clone, Default)]
pub struct CameraFadeColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

/// Camera fade instruction
#[derive(Debug, Clone, Default)]
pub struct CameraFadeInstruction {
    pub time_data: Option<CameraFadeTimeData>,
    pub color: Option<CameraFadeColor>,
}

/// Camera target instruction (v712+)
#[derive(Debug, Clone, Default)]
pub struct CameraTargetInstruction {
    /// Target center offset (optional)
    pub target_center_offset: Option<[f32; 3]>,
    /// Entity unique ID to target
    pub unique_entity_id: i64,
}

/// Camera FoV instruction (v827+)
#[derive(Debug, Clone, Default)]
pub struct CameraFovInstruction {
    pub fov: f32,
    pub ease_time: f32,
    pub ease_type: CameraEase,
    pub clear: bool,
}

/// Spline rotation option (v859+)
#[derive(Debug, Clone, Default)]
pub struct SplineRotationOption {
    pub key_frame_values: [f32; 3],
    pub key_frame_times: f32,
}

/// Camera spline instruction (v859+)
#[derive(Debug, Clone, Default)]
pub struct CameraSplineInstruction {
    pub total_time: f32,
    pub spline_type: CameraSplineType,
    pub curve: Vec<[f32; 3]>,
    pub progress_key_frames: Vec<[f32; 2]>,
    pub rotation_options: Vec<SplineRotationOption>,
}

/// Camera attach to entity instruction (v859+)
#[derive(Debug, Clone, Default)]
pub struct CameraAttachToEntityInstruction {
    pub unique_entity_id: i64,
}

/// Packet ID: 300
///
/// Sent to control the camera behavior.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraInstructionPacket.java
#[derive(Debug, Clone, Default)]
pub struct CameraInstructionPacket {
    /// Set instruction (optional)
    pub set_instruction: Option<CameraSetInstruction>,
    /// Clear camera flag
    pub clear: Option<bool>,
    /// Fade instruction (optional)
    pub fade_instruction: Option<CameraFadeInstruction>,
    /// Target instruction (v712+)
    pub target_instruction: Option<CameraTargetInstruction>,
    /// Remove target flag (v712+)
    pub remove_target: Option<bool>,
    /// FoV instruction (v827+)
    pub fov_instruction: Option<CameraFovInstruction>,
    /// Spline instruction (v859+)
    pub spline_instruction: Option<CameraSplineInstruction>,
    /// Attach instruction (v859+)
    pub attach_instruction: Option<CameraAttachToEntityInstruction>,
    /// Detach from entity (v859+)
    pub detach_from_entity: Option<bool>,
}

impl CameraInstructionPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 300;

    /// Create a new empty CameraInstructionPacket
    pub fn new() -> Self {
        Self::default()
    }
}

impl BedrockPacket for CameraInstructionPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // CameraInstruction not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for CameraInstructionPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // v575 uses NBT format - not supported here
        if version < 618 {
            return Err(ProtocolError::SerializeError(
                "CameraInstructionPacket v575 NBT format not supported".into()
            ));
        }

        // Set instruction
        write_optional(buf, &self.set_instruction, |buf, set| {
            write_set_instruction(buf, set, version)
        });

        // Clear flag
        write_optional_bool(buf, &self.clear);

        // Fade instruction
        write_optional(buf, &self.fade_instruction, |buf, fade| {
            write_optional(buf, &fade.time_data, |buf, time| {
                buf.put_f32_le(time.fade_in_time);
                buf.put_f32_le(time.wait_time);
                buf.put_f32_le(time.fade_out_time);
                Ok(())
            });
            write_optional(buf, &fade.color, |buf, color| {
                buf.put_f32_le(color.r);
                buf.put_f32_le(color.g);
                buf.put_f32_le(color.b);
                Ok(())
            });
            Ok(())
        });

        // v712+: Target instruction and remove target
        if version >= 712 {
            write_optional(buf, &self.target_instruction, |buf, target| {
                write_optional_vec3(buf, &target.target_center_offset);
                buf.put_i64_le(target.unique_entity_id);
                Ok(())
            });
            write_optional_bool(buf, &self.remove_target);
        }

        // v827+: FoV instruction
        if version >= 827 {
            write_optional(buf, &self.fov_instruction, |buf, fov| {
                buf.put_f32_le(fov.fov);
                buf.put_f32_le(fov.ease_time);
                buf.put_u8(fov.ease_type.ordinal());
                buf.put_u8(if fov.clear { 1 } else { 0 });
                Ok(())
            });
        }

        // v859+: Spline, attach, detach
        if version >= 859 {
            write_optional(buf, &self.spline_instruction, |buf, spline| {
                buf.put_f32_le(spline.total_time);
                buf.put_u8(spline.spline_type.ordinal());
                buf.write_unsigned_var_int(spline.curve.len() as u32);
                for v in &spline.curve {
                    buf.put_f32_le(v[0]);
                    buf.put_f32_le(v[1]);
                    buf.put_f32_le(v[2]);
                }
                buf.write_unsigned_var_int(spline.progress_key_frames.len() as u32);
                for v in &spline.progress_key_frames {
                    buf.put_f32_le(v[0]);
                    buf.put_f32_le(v[1]);
                }
                buf.write_unsigned_var_int(spline.rotation_options.len() as u32);
                for rot in &spline.rotation_options {
                    buf.put_f32_le(rot.key_frame_values[0]);
                    buf.put_f32_le(rot.key_frame_values[1]);
                    buf.put_f32_le(rot.key_frame_values[2]);
                    buf.put_f32_le(rot.key_frame_times);
                }
                Ok(())
            });
            write_optional(buf, &self.attach_instruction, |buf, attach| {
                buf.put_i64_le(attach.unique_entity_id);
                Ok(())
            });
            write_optional_bool(buf, &self.detach_from_entity);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // v575 uses NBT format - not supported here
        if version < 618 {
            return Err(ProtocolError::DeserializeError(
                "CameraInstructionPacket v575 NBT format not supported".into()
            ));
        }

        let mut packet = Self::new();

        // Set instruction
        packet.set_instruction = read_optional(buf, |buf| {
            read_set_instruction(buf, version)
        })?;

        // Clear flag
        packet.clear = read_optional_bool(buf)?;

        // Fade instruction
        packet.fade_instruction = read_optional(buf, |buf| {
            let time_data = read_optional(buf, |buf| {
                Ok(CameraFadeTimeData {
                    fade_in_time: buf.get_f32_le(),
                    wait_time: buf.get_f32_le(),
                    fade_out_time: buf.get_f32_le(),
                })
            })?;
            let color = read_optional(buf, |buf| {
                Ok(CameraFadeColor {
                    r: buf.get_f32_le(),
                    g: buf.get_f32_le(),
                    b: buf.get_f32_le(),
                })
            })?;
            Ok(CameraFadeInstruction { time_data, color })
        })?;

        // v712+: Target instruction and remove target
        if version >= 712 {
            packet.target_instruction = read_optional(buf, |buf| {
                let target_center_offset = read_optional_vec3(buf)?;
                let unique_entity_id = buf.get_i64_le();
                Ok(CameraTargetInstruction {
                    target_center_offset,
                    unique_entity_id,
                })
            })?;
            packet.remove_target = read_optional_bool(buf)?;
        }

        // v827+: FoV instruction
        if version >= 827 {
            packet.fov_instruction = read_optional(buf, |buf| {
                Ok(CameraFovInstruction {
                    fov: buf.get_f32_le(),
                    ease_time: buf.get_f32_le(),
                    ease_type: CameraEase::from_ordinal(buf.get_u8()),
                    clear: buf.get_u8() != 0,
                })
            })?;
        }

        // v859+: Spline, attach, detach
        if version >= 859 {
            packet.spline_instruction = read_optional(buf, |buf| {
                let total_time = buf.get_f32_le();
                let spline_type = CameraSplineType::from_ordinal(buf.get_u8());
                let curve_len = buf.read_unsigned_var_int()? as usize;
                let mut curve = Vec::with_capacity(curve_len);
                for _ in 0..curve_len {
                    curve.push([buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le()]);
                }
                let progress_len = buf.read_unsigned_var_int()? as usize;
                let mut progress_key_frames = Vec::with_capacity(progress_len);
                for _ in 0..progress_len {
                    progress_key_frames.push([buf.get_f32_le(), buf.get_f32_le()]);
                }
                let rot_len = buf.read_unsigned_var_int()? as usize;
                let mut rotation_options = Vec::with_capacity(rot_len);
                for _ in 0..rot_len {
                    rotation_options.push(SplineRotationOption {
                        key_frame_values: [buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le()],
                        key_frame_times: buf.get_f32_le(),
                    });
                }
                Ok(CameraSplineInstruction {
                    total_time,
                    spline_type,
                    curve,
                    progress_key_frames,
                    rotation_options,
                })
            })?;
            packet.attach_instruction = read_optional(buf, |buf| {
                Ok(CameraAttachToEntityInstruction {
                    unique_entity_id: buf.get_i64_le(),
                })
            })?;
            packet.detach_from_entity = read_optional_bool(buf)?;
        }

        Ok(packet)
    }
}

// Helper functions

fn write_optional<T, F>(buf: &mut BytesMut, opt: &Option<T>, write_fn: F)
where
    F: FnOnce(&mut BytesMut, &T) -> Result<(), ProtocolError>,
{
    if let Some(val) = opt {
        buf.put_u8(1);
        let _ = write_fn(buf, val);
    } else {
        buf.put_u8(0);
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

fn write_optional_vec2(buf: &mut BytesMut, opt: &Option<[f32; 2]>) {
    if let Some(v) = opt {
        buf.put_u8(1);
        buf.put_f32_le(v[0]);
        buf.put_f32_le(v[1]);
    } else {
        buf.put_u8(0);
    }
}

fn read_optional<T, F>(buf: &mut Bytes, read_fn: F) -> Result<Option<T>, ProtocolError>
where
    F: FnOnce(&mut Bytes) -> Result<T, ProtocolError>,
{
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }
    if buf.get_u8() != 0 {
        Ok(Some(read_fn(buf)?))
    } else {
        Ok(None)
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

fn write_set_instruction(buf: &mut BytesMut, set: &CameraSetInstruction, version: i32) -> Result<(), ProtocolError> {
    buf.put_i32_le(set.preset_id);

    // Ease
    write_optional(buf, &set.ease, |buf, ease| {
        buf.put_u8(ease.ease_type.ordinal());
        buf.put_f32_le(ease.time);
        Ok(())
    });

    // Position
    write_optional_vec3(buf, &set.pos);

    // Rotation
    write_optional_vec2(buf, &set.rot);

    // Facing (v618+)
    write_optional_vec3(buf, &set.facing);

    // View offset (v712+)
    if version >= 712 {
        write_optional_vec2(buf, &set.view_offset);
    }

    // Entity offset (v748+)
    if version >= 748 {
        write_optional_vec3(buf, &set.entity_offset);
    }

    // Default preset
    write_optional_bool(buf, &set.default_preset);

    // Remove ignore starting values (v818+)
    if version >= 818 {
        buf.put_u8(if set.remove_ignore_starting_values { 1 } else { 0 });
    }

    Ok(())
}

fn read_set_instruction(buf: &mut Bytes, version: i32) -> Result<CameraSetInstruction, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    let preset_id = buf.get_i32_le();

    // Ease
    let ease = read_optional(buf, |buf| {
        if buf.remaining() < 5 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(CameraEaseData {
            ease_type: CameraEase::from_ordinal(buf.get_u8()),
            time: buf.get_f32_le(),
        })
    })?;

    // Position
    let pos = read_optional_vec3(buf)?;

    // Rotation
    let rot = read_optional_vec2(buf)?;

    // Facing (v618+)
    let facing = read_optional_vec3(buf)?;

    // View offset (v712+)
    let view_offset = if version >= 712 {
        read_optional_vec2(buf)?
    } else {
        None
    };

    // Entity offset (v748+)
    let entity_offset = if version >= 748 {
        read_optional_vec3(buf)?
    } else {
        None
    };

    // Default preset
    let default_preset = read_optional_bool(buf)?;

    // Remove ignore starting values (v818+)
    let remove_ignore_starting_values = if version >= 818 {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        buf.get_u8() != 0
    } else {
        false
    };

    Ok(CameraSetInstruction {
        preset_id,
        ease,
        pos,
        rot,
        facing,
        view_offset,
        entity_offset,
        default_preset,
        remove_ignore_starting_values,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_camera_ease_roundtrip() {
        for i in 0..32 {
            let ease = CameraEase::from_ordinal(i);
            assert_eq!(ease.ordinal(), i);
        }
    }

    #[test]
    fn test_roundtrip_v618_empty() {
        let packet = CameraInstructionPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 618).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraInstructionPacket::deserialize(&mut read_buf, 618).unwrap();

        assert!(decoded.set_instruction.is_none());
        assert!(decoded.clear.is_none());
        assert!(decoded.fade_instruction.is_none());
    }

    #[test]
    fn test_roundtrip_v618_with_set() {
        let packet = CameraInstructionPacket {
            set_instruction: Some(CameraSetInstruction {
                preset_id: 1,
                ease: Some(CameraEaseData {
                    ease_type: CameraEase::EaseInQuad,
                    time: 0.5,
                }),
                pos: Some([1.0, 2.0, 3.0]),
                rot: Some([45.0, 90.0]),
                facing: None,
                view_offset: None,
                entity_offset: None,
                default_preset: Some(true),
                remove_ignore_starting_values: false,
            }),
            clear: Some(false),
            fade_instruction: None,
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 618).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraInstructionPacket::deserialize(&mut read_buf, 618).unwrap();

        let set = decoded.set_instruction.unwrap();
        assert_eq!(set.preset_id, 1);
        assert_eq!(set.ease.as_ref().unwrap().ease_type, CameraEase::EaseInQuad);
        assert_eq!(set.pos, Some([1.0, 2.0, 3.0]));
        assert_eq!(set.rot, Some([45.0, 90.0]));
        assert_eq!(decoded.clear, Some(false));
    }

    #[test]
    fn test_roundtrip_v618_with_fade() {
        let packet = CameraInstructionPacket {
            set_instruction: None,
            clear: None,
            fade_instruction: Some(CameraFadeInstruction {
                time_data: Some(CameraFadeTimeData {
                    fade_in_time: 0.5,
                    wait_time: 1.0,
                    fade_out_time: 0.5,
                }),
                color: Some(CameraFadeColor {
                    r: 1.0,
                    g: 0.5,
                    b: 0.0,
                }),
            }),
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 618).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraInstructionPacket::deserialize(&mut read_buf, 618).unwrap();

        let fade = decoded.fade_instruction.unwrap();
        let time = fade.time_data.unwrap();
        assert_eq!(time.fade_in_time, 0.5);
        assert_eq!(time.wait_time, 1.0);
        let color = fade.color.unwrap();
        assert_eq!(color.r, 1.0);
    }

    #[test]
    fn test_roundtrip_v712_with_target() {
        let packet = CameraInstructionPacket {
            set_instruction: None,
            clear: None,
            fade_instruction: None,
            target_instruction: Some(CameraTargetInstruction {
                target_center_offset: Some([0.0, 1.5, 0.0]),
                unique_entity_id: 12345,
            }),
            remove_target: Some(false),
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraInstructionPacket::deserialize(&mut read_buf, 712).unwrap();

        let target = decoded.target_instruction.unwrap();
        assert_eq!(target.unique_entity_id, 12345);
        assert_eq!(target.target_center_offset, Some([0.0, 1.5, 0.0]));
    }

    #[test]
    fn test_roundtrip_v748_with_entity_offset() {
        let packet = CameraInstructionPacket {
            set_instruction: Some(CameraSetInstruction {
                preset_id: 5,
                ease: None,
                pos: None,
                rot: None,
                facing: None,
                view_offset: Some([0.1, 0.2]),
                entity_offset: Some([1.0, 2.0, 3.0]),
                default_preset: None,
                remove_ignore_starting_values: false,
            }),
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 748).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraInstructionPacket::deserialize(&mut read_buf, 748).unwrap();

        let set = decoded.set_instruction.unwrap();
        assert_eq!(set.view_offset, Some([0.1, 0.2]));
        assert_eq!(set.entity_offset, Some([1.0, 2.0, 3.0]));
    }

    #[test]
    fn test_roundtrip_v827_with_fov() {
        let packet = CameraInstructionPacket {
            fov_instruction: Some(CameraFovInstruction {
                fov: 90.0,
                ease_time: 0.25,
                ease_type: CameraEase::EaseOutCubic,
                clear: false,
            }),
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 827).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraInstructionPacket::deserialize(&mut read_buf, 827).unwrap();

        let fov = decoded.fov_instruction.unwrap();
        assert_eq!(fov.fov, 90.0);
        assert_eq!(fov.ease_type, CameraEase::EaseOutCubic);
    }

    #[test]
    fn test_roundtrip_v859_with_spline() {
        let packet = CameraInstructionPacket {
            spline_instruction: Some(CameraSplineInstruction {
                total_time: 5.0,
                spline_type: CameraSplineType::CatmullRom,
                curve: vec![[0.0, 0.0, 0.0], [10.0, 5.0, 10.0], [20.0, 0.0, 0.0]],
                progress_key_frames: vec![[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]],
                rotation_options: vec![
                    SplineRotationOption {
                        key_frame_values: [0.0, 0.0, 0.0],
                        key_frame_times: 0.0,
                    },
                ],
            }),
            attach_instruction: Some(CameraAttachToEntityInstruction {
                unique_entity_id: 9999,
            }),
            detach_from_entity: Some(true),
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 859).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CameraInstructionPacket::deserialize(&mut read_buf, 859).unwrap();

        let spline = decoded.spline_instruction.unwrap();
        assert_eq!(spline.total_time, 5.0);
        assert_eq!(spline.spline_type, CameraSplineType::CatmullRom);
        assert_eq!(spline.curve.len(), 3);

        let attach = decoded.attach_instruction.unwrap();
        assert_eq!(attach.unique_entity_id, 9999);
        assert_eq!(decoded.detach_from_entity, Some(true));
    }

    #[test]
    fn test_v575_not_supported() {
        let packet = CameraInstructionPacket::new();
        let mut buf = BytesMut::new();
        let result = packet.serialize(&mut buf, 575);
        assert!(result.is_err());
    }
}
