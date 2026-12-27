//! Records the screen of the player
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerVideoCapturePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerVideoCapturePacket.java

use crate::types::{ProtocolResult, VarIntRead};
use crate::wire::prelude::*;
use bytes::{BufMut, Bytes, BytesMut};

#[derive(Debug, Clone, Default, PartialEq)]
pub enum VideoCaptureAction {
    #[default]
    Stop,
    Start {
        frame_rate: i32,
        file_prefix: String,
    },
    /// Every other id, like in Java
    Unknown,
}

impl Wire for VideoCaptureAction {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        match self {
            Self::Stop => buf.put_u8(0),
            Self::Start { frame_rate, file_prefix } => {
                buf.put_u8(1);
                buf.put_i32_le(*frame_rate);
                file_prefix.write(buf, version)?;
            }
            Self::Unknown => buf.put_u8(2),
        }
        Ok(())
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        Ok(match u8::read(buf, version)? {
            0 => Self::Stop,
            1 => Self::Start { frame_rate: buf.read_i32_le()?, file_prefix: Wire::read(buf, version)? },
            _ => Self::Unknown,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 324, internal = true)]
pub struct PlayerVideoCapturePacket {
    pub action: VideoCaptureAction,
}
