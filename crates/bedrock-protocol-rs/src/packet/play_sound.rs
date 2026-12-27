//! A sound at a place
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlaySoundPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlaySoundPacket.java

use bytes::{Bytes, BytesMut};

use crate::types::ProtocolResult;
use crate::wire::prelude::*;
use crate::wire::{BlockPos, Codec, VarInt, VarUint};

/// A block position in eighths of a block
struct Eighths;
impl Codec<Vector3f> for Eighths {
    fn write(position: &Vector3f, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let [x, y, z] = [position.x, position.y, position.z].map(|value| (value * 8.0).floor() as i32);
        BlockPos::write(&Vector3i::new(x, y, z), buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vector3f> {
        let Vector3i { x, y, z } = BlockPos::read(buf, version)?;
        Ok(Vector3f::new(x as f32 / 8.0, y as f32 / 8.0, z as f32 / 8.0))
    }
}

struct LoopCount;
impl Codec<i32> for LoopCount {
    fn write(count: &i32, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2193 {
            VarInt::write(count, buf, version)
        } else {
            VarUint::write(count, buf, version)
        }
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<i32> {
        if version >= 2193 {
            VarInt::read(buf, version)
        } else {
            VarUint::read(buf, version)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct SoundAttachOptions {
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 86, internal = true)]
pub struct PlaySoundPacket {
    pub sound: String,
    #[wire(Eighths)]
    pub position: Vector3f,
    pub volume: f32,
    pub pitch: f32,
    #[since(2168)]
    #[wire(LoopCount)]
    pub loop_count: i32,
    #[since(2193)]
    pub bypass_listener_range_check: bool,
    #[since(975)]
    pub server_sound_handle: Option<i64>,
    #[since(2193)]
    pub playback_position_seconds: Option<f32>,
    #[since(2259)]
    pub start_delay_seconds: Option<f32>,
    #[since(2259)]
    pub sound_attach_options: Option<SoundAttachOptions>,
}

impl PlaySoundPacket {
    pub fn new(sound: impl Into<String>, position: Vector3f, volume: f32, pitch: f32) -> Self {
        Self { sound: sound.into(), position, volume, pitch, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Vector3f.toInt` goes down below 0, too
    #[test]
    fn positions_are_rounded_down() {
        for (position, expected) in [(-684.3, -684.375), (-0.01, -0.125), (0.99, 0.875), (-2.0, -2.0)] {
            let mut buf = BytesMut::new();
            Eighths::write(&Vector3f::new(position, position, position), &mut buf, 2259).unwrap();
            let read = Eighths::read(&mut buf.freeze(), 2259).unwrap();
            assert_eq!(read, Vector3f::new(expected, expected, expected));
        }
    }
}
