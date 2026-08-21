//! Client cache blob acknowledgement packet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientCacheBlobStatusPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientCacheBlobStatusPacket.java

use std::any::Any;

use bytes::{Bytes, BytesMut};

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Reports cache blob hashes accepted (`acks`) or rejected (`naks`) by the client.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClientCacheBlobStatusPacket {
    pub acks: Vec<i64>,
    pub naks: Vec<i64>,
}

impl BedrockPacket for ClientCacheBlobStatusPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ClientCacheBlobStatus
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ClientCacheBlobStatusPacket {
    fn packet_id() -> u32 {
        135
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 1001 {
            write_hashes(buf, &self.naks);
            write_hashes(buf, &self.acks);
        } else {
            // v361 writes both lengths before either array body.
            buf.write_unsigned_var_int(self.naks.len() as u32);
            buf.write_unsigned_var_int(self.acks.len() as u32);
            for hash in &self.naks {
                buf.write_i64_le(*hash);
            }
            for hash in &self.acks {
                buf.write_i64_le(*hash);
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let (naks, acks) = if version >= 1001 {
            (read_hashes(buf, 4095)?, read_hashes(buf, 4095)?)
        } else {
            let naks_len = checked_len(buf.read_unsigned_var_int()?, "naks")?;
            let acks_len = checked_len(buf.read_unsigned_var_int()?, "acks")?;
            (
                read_hash_body(buf, naks_len)?,
                read_hash_body(buf, acks_len)?,
            )
        };
        Ok(Self { acks, naks })
    }
}

fn write_hashes(buf: &mut BytesMut, hashes: &[i64]) {
    buf.write_unsigned_var_int(hashes.len() as u32);
    for hash in hashes {
        buf.write_i64_le(*hash);
    }
}

fn read_hashes(buf: &mut Bytes, max: usize) -> Result<Vec<i64>, ProtocolError> {
    let len = buf.read_unsigned_var_int()? as usize;
    if len > max {
        return Err(ProtocolError::DeserializeError(format!(
            "cache blob hash list contains {len} entries, maximum is {max}"
        )));
    }
    read_hash_body(buf, len)
}

fn checked_len(value: u32, name: &str) -> Result<usize, ProtocolError> {
    let len = value as usize;
    // Matches the codec helper's configured list-size guard. The v1001
    // serializer additionally supplies this same explicit 4095 maximum.
    if len > 4095 {
        return Err(ProtocolError::DeserializeError(format!(
            "cache blob {name} list contains {len} entries, maximum is 4095"
        )));
    }
    Ok(len)
}

fn read_hash_body(buf: &mut Bytes, len: usize) -> Result<Vec<i64>, ProtocolError> {
    let mut hashes = Vec::with_capacity(len);
    for _ in 0..len {
        hashes.push(buf.read_i64_le()?);
    }
    Ok(hashes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet() -> ClientCacheBlobStatusPacket {
        ClientCacheBlobStatusPacket {
            acks: vec![0x1122_3344_5566_7788, -7],
            naks: vec![9],
        }
    }

    #[test]
    fn v361_writes_both_lengths_before_hashes() {
        let packet = packet();
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 944).unwrap();
        assert_eq!(&bytes[..2], &[1, 2]);
        let decoded = ClientCacheBlobStatusPacket::deserialize(&mut bytes.freeze(), 944).unwrap();
        assert_eq!(decoded, packet);
    }

    #[test]
    fn v1001_interleaves_each_length_and_body() {
        let packet = packet();
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 1001).unwrap();
        assert_eq!(bytes[0], 1);
        assert_eq!(bytes[9], 2);
        let decoded = ClientCacheBlobStatusPacket::deserialize(&mut bytes.freeze(), 1001).unwrap();
        assert_eq!(decoded, packet);
    }
}
