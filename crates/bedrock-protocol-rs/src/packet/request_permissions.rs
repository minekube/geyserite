//! RequestPermissionsPacket - sent by BDS clients when opening server settings menu
//!
//! Ported from: org.cloudburstmc.protocol.bedrock.packet.RequestPermissionsPacket
//! Link: https://github.com/CloudburstMC/Protocol/blob/develop/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RequestPermissionsPacket.java

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::types::{ProtocolError, ReadExt, WriteExt};
use crate::VersionedPacket;

/// Sent occasionally by a BDS client when opening the client side server settings menu.
#[derive(Debug, Clone, Default)]
pub struct RequestPermissionsPacket {
    /// The unique entity ID of the player
    pub unique_entity_id: i64,
    /// The permission level being requested
    pub permissions: RequestPlayerPermission,
    /// Custom permissions flags
    pub custom_permissions: u16,
}

/// Player permission level for RequestPermissionsPacket
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum RequestPlayerPermission {
    Visitor = 0,
    #[default]
    Member = 1,
    Operator = 2,
    Custom = 3,
}

impl RequestPlayerPermission {
    pub fn from_i32(value: i32) -> Self {
        match value {
            0 => Self::Visitor,
            1 => Self::Member,
            2 => Self::Operator,
            3 => Self::Custom,
            _ => Self::Member,
        }
    }
}

impl VersionedPacket for RequestPermissionsPacket {
    fn packet_id() -> u32 {
        185
    }

    // Protocol version unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.put_i64_le(self.unique_entity_id);
        buf.write_var_i32(self.permissions as i32);
        buf.put_u16_le(self.custom_permissions);
        Ok(())
    }

    // Protocol version unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let unique_entity_id = buf.get_i64_le();
        let permissions = RequestPlayerPermission::from_i32(buf.read_var_i32()?);
        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let custom_permissions = buf.get_u16_le();

        Ok(Self {
            unique_entity_id,
            permissions,
            custom_permissions,
        })
    }
}
