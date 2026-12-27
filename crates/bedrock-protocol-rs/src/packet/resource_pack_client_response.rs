//! What the client says about the resource packs it was offered
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackClientResponsePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ResourcePackClientResponsePacket.java

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{check_len, limits, read_entries, Codec, Wire, WireInt, U8};

crate::wire::wire_enum! {
    pub enum ResourcePackResponse {
        None = 0,
        Refused = 1,
        /// The client asks for the packs with these ids
        SendPacks = 2,
        HaveAllPacks = 3,
        Completed = 4,
    }
}

/// The names of the responses since 2168, without the first one
const RESPONSE_NAMES: [&str; 4] = ["cancel", "downloading", "downloadingfinished", "resourcepackstackfinished"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResourcePackClientResponsePacket {
    pub response: ResourcePackResponse,
    pub pack_ids: Vec<String>,
}

impl VersionedPacket for ResourcePackClientResponsePacket {
    fn packet_id() -> u32 {
        8
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version < 2168 {
            U8::write(&self.response, buf, version)?;
            (self.pack_ids.len() as u16).write(buf, version)?;
            return self.pack_ids.iter().try_for_each(|id| id.write(buf, version));
        }
        let id = (self.response as u32).checked_sub(1);
        let id = id.ok_or_else(|| ProtocolError::SerializeError("no response can't be sent since 2168".into()))?;
        buf.write_unsigned_var_int(id);
        buf.write_string(RESPONSE_NAMES[id as usize]);
        if self.response == ResourcePackResponse::SendPacks {
            self.pack_ids.write(buf, version)
        } else {
            Ok(())
        }
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        if version < 2168 {
            let response = U8::read(buf, version)?;
            let len = check_len(u16::read(buf, version)?.into(), limits::LIST)?;
            return Ok(Self { response, pack_ids: read_entries(buf, len, |buf| Wire::read(buf, version))? });
        }
        let response = WireInt::from_wire(i64::from(buf.read_unsigned_var_int()?) + 1)?;
        buf.read_string()?;
        let has_ids = response == ResourcePackResponse::SendPacks;
        Ok(Self { response, pack_ids: if has_ids { Wire::read(buf, version)? } else { Vec::new() } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(response: ResourcePackResponse, pack_ids: &[&str], version: i32) -> Vec<u8> {
        let packet =
            ResourcePackClientResponsePacket { response, pack_ids: pack_ids.iter().map(ToString::to_string).collect() };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        assert_eq!(ResourcePackClientResponsePacket::deserialize(&mut buf.clone().freeze(), version).unwrap(), packet);
        buf.to_vec()
    }

    #[test]
    fn has_the_bytes_of_cloudburst() {
        assert_eq!(bytes(ResourcePackResponse::SendPacks, &["a"], 1001), [2, 1, 0, 1, b'a']);
        assert_eq!(bytes(ResourcePackResponse::Completed, &[], 1001), [4, 0, 0]);
        assert_eq!(
            bytes(ResourcePackResponse::SendPacks, &["a"], 2168),
            [&[1, 11][..], b"downloading", &[1, 1, b'a']].concat()
        );
        assert_eq!(bytes(ResourcePackResponse::Refused, &[], 2168), [&[0, 6][..], b"cancel"].concat());
    }

    #[test]
    fn unknown_responses_are_errors() {
        let read = |bytes: &'static [u8], version| {
            ResourcePackClientResponsePacket::deserialize(&mut Bytes::from_static(bytes), version)
        };
        assert!(read(&[0xff, 0xff, 0xff, 0xff, 0xf, 0], 2168).is_err());
        assert!(read(&[0xff, 1, 0], 2168).is_err());
        assert!(read(&[4, 0], 2168).is_err());
        assert!(read(&[5, 0, 0], 1001).is_err());
        // More ids than there are bytes
        assert!(read(&[2, 0xff, 0xff], 1001).is_err());
    }
}
