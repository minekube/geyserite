//! The cameras that `CameraInstructionPacket` can use
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraPresetsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraPresetsPacket.java

use bytes::{Bytes, BytesMut};

use crate::types::ProtocolResult;
use crate::wire::prelude::*;
use crate::wire::{Codec, I32Le, U8};

wire_enum! {
    pub enum CameraAudioListener {
        Camera = 0,
        Player = 1,
    }
}

wire_enum! {
    pub enum ControlScheme {
        LockedPlayerRelativeStrafe = 0,
        CameraRelative = 1,
        CameraRelativeStrafe = 2,
        PlayerRelative = 3,
        PlayerRelativeStrafe = 4,
    }
}

struct TargetMode;
impl Codec<i32> for TargetMode {
    fn write(mode: &i32, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2225 {
            U8::write(mode, buf, version)
        } else {
            I32Le::write(mode, buf, version)
        }
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<i32> {
        if version >= 2225 {
            U8::read(buf, version)
        } else {
            I32Le::read(buf, version)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraAimAssistPreset {
    pub identifier: Option<String>,
    #[wire(Opt<TargetMode>)]
    pub target_mode: Option<i32>,
    pub angle: Option<Vector2f>,
    pub distance: Option<f32>,
}

/// Every coordinate says on its own if it's there
struct Coordinates;
impl Codec<Option<Vector3f>> for Coordinates {
    fn write(pos: &Option<Vector3f>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        pos.map(|pos| pos.x).write(buf, version)?;
        pos.map(|pos| pos.y).write(buf, version)?;
        pos.map(|pos| pos.z).write(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Option<Vector3f>> {
        let [x, y, z]: [Option<f32>; 3] =
            [Wire::read(buf, version)?, Wire::read(buf, version)?, Wire::read(buf, version)?];
        Ok(x.zip(y).zip(z).map(|((x, y), z)| Vector3f { x, y, z }))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraPreset {
    pub identifier: String,
    pub parent_preset: String,
    #[wire(Coordinates)]
    pub pos: Option<Vector3f>,
    pub pitch: Option<f32>,
    pub yaw: Option<f32>,
    pub rotation_speed: Option<f32>,
    pub snap_to_target: Option<bool>,
    pub horizontal_rotation_limit: Option<Vector2f>,
    pub vertical_rotation_limit: Option<Vector2f>,
    pub continue_targeting: Option<bool>,
    pub block_listening_radius: Option<f32>,
    pub view_offset: Option<Vector2f>,
    pub entity_offset: Option<Vector3f>,
    pub radius: Option<f32>,
    pub min_yaw_limit: Option<f32>,
    pub max_yaw_limit: Option<f32>,
    #[wire(Opt<U8>)]
    pub listener: Option<CameraAudioListener>,
    pub play_effect: Option<bool>,
    pub aim_assist_preset: Option<CameraAimAssistPreset>,
    #[wire(Opt<U8>)]
    pub control_scheme: Option<ControlScheme>,
    #[since(2193)]
    pub apply_inherited_starting_rotation: bool,
    #[since(2193)]
    pub starting_rotation: Option<Vector2f>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 198, internal = true)]
pub struct CameraPresetsPacket {
    pub presets: Vec<CameraPreset>,
}

impl CameraPresetsPacket {
    pub fn with_presets(presets: Vec<CameraPreset>) -> Self {
        Self { presets }
    }
}
