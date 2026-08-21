//! Client graphics and filtering option updates.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateClientOptionsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateClientOptionsPacket.java

use std::any::Any;

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Client graphics mode ordinal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GraphicsMode {
    Simple = 0,
    Fancy = 1,
    Advanced = 2,
    RayTraced = 3,
}

impl TryFrom<u8> for GraphicsMode {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Simple),
            1 => Ok(Self::Fancy),
            2 => Ok(Self::Advanced),
            3 => Ok(Self::RayTraced),
            _ => Err(ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateClientOptionsPacket {
    pub graphics_mode: Option<GraphicsMode>,
    /// Added in v975.
    pub filter_profanity_change: Option<bool>,
}

impl BedrockPacket for UpdateClientOptionsPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::UpdateClientOptions
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for UpdateClientOptionsPacket {
    fn packet_id() -> u32 {
        323
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_bool(self.graphics_mode.is_some());
        if let Some(mode) = self.graphics_mode {
            buf.put_u8(mode as u8);
        }
        if version >= 975 {
            buf.write_bool(self.filter_profanity_change.is_some());
            if let Some(filter_profanity) = self.filter_profanity_change {
                buf.write_bool(filter_profanity);
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let graphics_mode = if buf.read_bool()? {
            if !buf.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            Some(GraphicsMode::try_from(buf.get_u8())?)
        } else {
            None
        };
        let filter_profanity_change = if version >= 975 && buf.read_bool()? {
            Some(buf.read_bool()?)
        } else {
            None
        };
        Ok(Self {
            graphics_mode,
            filter_profanity_change,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v786_only_writes_graphics_mode() {
        let packet = UpdateClientOptionsPacket {
            graphics_mode: Some(GraphicsMode::RayTraced),
            filter_profanity_change: Some(false),
        };
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 924).unwrap();
        assert_eq!(&bytes[..], &[1, 3]);
        let decoded = UpdateClientOptionsPacket::deserialize(&mut bytes.freeze(), 924).unwrap();
        assert_eq!(decoded.graphics_mode, packet.graphics_mode);
        assert_eq!(decoded.filter_profanity_change, None);
    }

    #[test]
    fn v975_appends_optional_filter_change() {
        let packet = UpdateClientOptionsPacket {
            graphics_mode: None,
            filter_profanity_change: Some(false),
        };
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 975).unwrap();
        assert_eq!(&bytes[..], &[0, 1, 0]);
        let decoded = UpdateClientOptionsPacket::deserialize(&mut bytes.freeze(), 975).unwrap();
        assert_eq!(decoded, packet);
    }
}
