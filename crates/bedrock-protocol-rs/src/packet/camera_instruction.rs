//! Moves, fades or attaches the camera
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraInstructionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraInstructionPacket.java

use bytes::{BufMut, Bytes, BytesMut};

use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{prelude::*, read_list, write_list, Codec, OptSince, U8};

wire_enum! {
    pub enum CameraEase {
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
}

const EASE_NAMES: [&str; 32] = [
    "linear", "spring", "in_sine", "out_sine", "in_out_sine", "in_quad",
    "out_quad", "in_out_quad", "in_cubic", "out_cubic", "in_out_cubic", "in_quart",
    "out_quart", "in_out_quart", "in_quint", "out_quint", "in_out_quint", "in_expo",
    "out_expo", "in_out_expo", "in_circ", "out_circ", "in_out_circ", "in_back",
    "out_back", "in_out_back", "in_elastic", "out_elastic", "in_out_elastic", "in_bounce",
    "out_bounce", "in_out_bounce",
];

wire_enum! {
    pub enum CameraSplineType {
        CatmullRom = 0,
        Linear = 1,
    }
}

const SPLINE_TYPE_NAMES: [&str; 2] = ["catmullrom", "linear"];

/// The number of a name in the list
fn read_name(buf: &mut Bytes, names: &[&str]) -> ProtocolResult<i64> {
    let name = buf.read_string()?;
    let id = names.iter().position(|known| *known == name);
    id.map(|id| id as i64).ok_or_else(|| ProtocolError::DeserializeError(format!("unknown name {name}")))
}

/// The name of the ease since version 944, its id before
pub(super) struct Ease;
impl Codec<CameraEase> for Ease {
    fn write(ease: &CameraEase, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 944 { EaseName::write(ease, buf, version) } else { U8::write(ease, buf, version) }
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<CameraEase> {
        if version >= 944 { EaseName::read(buf, version) } else { U8::read(buf, version) }
    }
}

pub(super) struct EaseName;
impl Codec<CameraEase> for EaseName {
    fn write(ease: &CameraEase, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        buf.write_string(EASE_NAMES[*ease as usize]);
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<CameraEase> {
        crate::wire::WireInt::from_wire(read_name(buf, &EASE_NAMES)?)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraEaseData {
    #[wire(U8)]
    pub ease_type: CameraEase,
    pub time: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraSetInstruction {
    /// Runtime id of the camera preset
    #[wire(I32Le)]
    pub preset_id: i32,
    pub ease: Option<CameraEaseData>,
    pub pos: Option<Vector3f>,
    pub rot: Option<Vector2f>,
    pub facing: Option<Vector3f>,
    pub view_offset: Option<Vector2f>,
    pub entity_offset: Option<Vector3f>,
    pub default_preset: Option<bool>,
    pub remove_ignore_starting_values: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraFadeTimeData {
    pub fade_in_time: f32,
    pub wait_time: f32,
    pub fade_out_time: f32,
}

/// From 0 to 1
#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraFadeColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraFadeInstruction {
    pub time_data: Option<CameraFadeTimeData>,
    pub color: Option<CameraFadeColor>,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraTargetInstruction {
    pub target_center_offset: Option<Vector3f>,
    pub unique_entity_id: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraFovInstruction {
    pub fov: f32,
    pub ease_time: f32,
    #[wire(super::camera_instruction::Ease)]
    pub ease_type: CameraEase,
    pub clear: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SplineProgressOption {
    pub value: f32,
    pub time: f32,
    /// Only the [`CameraSplinePacket`](super::CameraSplinePacket) can go without, since version 2225
    pub ease: Option<CameraEase>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SplineRotationOption {
    pub key_frame_values: Vector3f,
    pub key_frame_times: f32,
    pub ease: Option<CameraEase>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CameraSplineInstruction {
    pub total_time: f32,
    pub spline_type: CameraSplineType,
    pub curve: Vec<Vector3f>,
    pub progress_key_frames: Vec<SplineProgressOption>,
    pub rotation_options: Vec<SplineRotationOption>,
    pub spline_identifier: String,
    pub load_from_json: bool,
}

impl CameraSplineInstruction {
    fn write_with<E: Codec<Option<CameraEase>>>(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        self.curve.write(buf, version)?;
        write_list(buf, &self.progress_key_frames, |buf, frame| {
            buf.put_f32_le(frame.value);
            buf.put_f32_le(frame.time);
            E::write(&frame.ease, buf, version)
        })?;
        write_list(buf, &self.rotation_options, |buf, option| {
            option.key_frame_values.write(buf, version)?;
            buf.put_f32_le(option.key_frame_times);
            E::write(&option.ease, buf, version)
        })
    }

    fn read_with<E: Codec<Option<CameraEase>>>(&mut self, buf: &mut Bytes, version: i32) -> ProtocolResult<()> {
        self.curve = Wire::read(buf, version)?;
        self.progress_key_frames = read_list(buf, |buf| {
            Ok(SplineProgressOption {
                value: Wire::read(buf, version)?,
                time: Wire::read(buf, version)?,
                ease: E::read(buf, version)?,
            })
        })?;
        self.rotation_options = read_list(buf, |buf| {
            Ok(SplineRotationOption {
                key_frame_values: Wire::read(buf, version)?,
                key_frame_times: Wire::read(buf, version)?,
                ease: E::read(buf, version)?,
            })
        })?;
        Ok(())
    }

    fn write_source(&self, buf: &mut BytesMut) {
        buf.write_string(&self.spline_identifier);
        buf.write_bool(self.load_from_json);
    }

    fn read_source(&mut self, buf: &mut Bytes) -> ProtocolResult<()> {
        self.spline_identifier = buf.read_string()?;
        self.load_from_json = buf.read_bool()?;
        Ok(())
    }
}

/// `CameraInstructionSerializer.writeSplineInstruction`
impl Wire for CameraSplineInstruction {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        self.total_time.write(buf, version)?;
        U8::write(&self.spline_type, buf, version)?;
        self.write_with::<OptSince<{ i32::MAX }, Ease>>(buf, version)?;
        self.write_source(buf);
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let total_time = Wire::read(buf, version)?;
        let mut spline = Self { total_time, spline_type: U8::read(buf, version)?, ..Default::default() };
        spline.read_with::<OptSince<{ i32::MAX }, Ease>>(buf, version)?;
        spline.read_source(buf)?;
        Ok(spline)
    }
}

/// `CameraSplineSerializer`: the names instead of the ids
pub(super) struct NamedSpline;
impl Codec<CameraSplineInstruction> for NamedSpline {
    fn write(spline: &CameraSplineInstruction, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        spline.total_time.write(buf, version)?;
        buf.write_string(SPLINE_TYPE_NAMES[spline.spline_type as usize]);
        spline.write_with::<OptSince<2225, EaseName>>(buf, version)?;
        if (944..2225).contains(&version) {
            spline.write_source(buf);
        }
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<CameraSplineInstruction> {
        let total_time = Wire::read(buf, version)?;
        let spline_type = crate::wire::WireInt::from_wire(read_name(buf, &SPLINE_TYPE_NAMES)?)?;
        let mut spline = CameraSplineInstruction { total_time, spline_type, ..Default::default() };
        spline.read_with::<OptSince<2225, EaseName>>(buf, version)?;
        if (944..2225).contains(&version) {
            spline.read_source(buf)?;
        }
        Ok(spline)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraAttachToEntityInstruction {
    pub unique_entity_id: i64,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 300, internal = true)]
pub struct CameraInstructionPacket {
    pub set_instruction: Option<CameraSetInstruction>,
    pub clear: Option<bool>,
    pub fade_instruction: Option<CameraFadeInstruction>,
    pub target_instruction: Option<CameraTargetInstruction>,
    pub remove_target: Option<bool>,
    pub fov_instruction: Option<CameraFovInstruction>,
    pub spline_instruction: Option<CameraSplineInstruction>,
    pub attach_instruction: Option<CameraAttachToEntityInstruction>,
    pub detach_from_entity: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;

    fn bytes(packet: &CameraInstructionPacket, version: i32) -> Vec<u8> {
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        assert_eq!(&CameraInstructionPacket::deserialize(&mut buf.clone().freeze(), version).unwrap(), packet);
        buf.to_vec()
    }

    #[test]
    fn a_position_with_an_ease() {
        let packet = CameraInstructionPacket {
            set_instruction: Some(CameraSetInstruction {
                preset_id: 1,
                ease: Some(CameraEaseData { ease_type: CameraEase::EaseInSine, time: 1.0 }),
                rot: Some(Vector2f::new(0.0, 1.0)),
                ..Default::default()
            }),
            clear: Some(true),
            ..Default::default()
        };
        let one = [0, 0, 0x80, 0x3f];
        let expected = [
            &[1, 1, 0, 0, 0, 1, 2][..], &one, &[0, 1, 0, 0, 0, 0], &one, &[0, 0, 0, 0, 0],
            &[1, 1, 0, 0, 0, 0, 0, 0, 0],
        ];
        assert_eq!(bytes(&packet, 2169), expected.concat());
    }

    #[test]
    fn the_field_of_view_names_its_ease_since_944() {
        let fov = CameraFovInstruction { ease_type: CameraEase::EaseOutQuad, clear: true, ..Default::default() };
        let packet = CameraInstructionPacket { fov_instruction: Some(fov), ..Default::default() };
        assert_eq!(bytes(&packet, 924), [0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 6, 1, 0, 0, 0]);
        assert_eq!(
            bytes(&packet, 944),
            [&[0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 8][..], b"out_quad", &[1, 0, 0, 0]].concat()
        );
    }

    #[test]
    fn a_spline_names_its_ease_since_944() {
        let spline = CameraSplineInstruction {
            spline_type: CameraSplineType::Linear,
            progress_key_frames: vec![SplineProgressOption { ease: Some(CameraEase::Spring), ..Default::default() }],
            spline_identifier: "s".into(),
            load_from_json: true,
            ..Default::default()
        };
        let packet = CameraInstructionPacket { spline_instruction: Some(spline), ..Default::default() };
        let start = [0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0];
        let end = [0, 1, b's', 1, 0, 0];
        assert_eq!(bytes(&packet, 924), [&start[..], &[1], &end].concat());
        assert_eq!(bytes(&packet, 944), [&start[..], &[6], b"spring", &end].concat());
    }

    #[test]
    fn unknown_names_and_short_input_are_errors() {
        let bytes = [&[0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1][..], b"x", &[1, 0, 0, 0]].concat();
        assert!(CameraInstructionPacket::deserialize(&mut bytes.into(), 2169).is_err());
        assert!(CameraInstructionPacket::deserialize(&mut Bytes::from_static(&[1, 1]), 2169).is_err());
    }
}
