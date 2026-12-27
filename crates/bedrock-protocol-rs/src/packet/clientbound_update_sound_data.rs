//! Clientbound update sound data packet
//!
//! Changes a sound that already plays.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundUpdateSoundDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundUpdateSoundDataPacket.java

use bytes::{BufMut, Bytes, BytesMut};

use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::prelude::*;

#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum SoundData {
    #[id(0)]
    Stop,
    #[id(1)]
    SetVolume(f32),
    #[id(2)]
    SetPitch(f32),
    #[id(3)]
    Fade { duration: f32, target_volume: f32 },
    #[id(4)]
    SeekTo(f32),
    #[id(5)]
    Pause,
    #[id(6)]
    Resume,
}

impl SoundData {
    fn id(&self) -> u8 {
        match self {
            Self::Stop => 0,
            Self::SetVolume(_) => 1,
            Self::SetPitch(_) => 2,
            Self::Fade { .. } => 3,
            Self::SeekTo(_) => 4,
            Self::Pause => 5,
            Self::Resume => 6,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClientboundUpdateSoundDataPacket {
    pub server_sound_handle: i64,
    /// Before 2168 a sound can only be stopped. From 2168 to 2224 there is a place for one change of
    /// each kind, where [`SoundData::Stop`] stands for none. Since 2225 a packet has one change.
    pub changes: Vec<SoundData>,
}

impl ClientboundUpdateSoundDataPacket {
    pub const PACKET_ID: u32 = 348;
}

impl VersionedPacket for ClientboundUpdateSoundDataPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        buf.put_i64_le(self.server_sound_handle);
        if version >= 2225 {
            let [change] = &self.changes[..] else {
                return Err(ProtocolError::SerializeError(format!(
                    "one change of a sound, not {}",
                    self.changes.len()
                )));
            };
            let mut data = BytesMut::new();
            change.write(&mut data, version)?;
            // The id comes twice, first as a varint
            buf.put_u8(change.id());
            buf.extend_from_slice(&data);
        } else if version >= 2168 {
            for id in 0..=6 {
                self.changes.iter().find(|change| change.id() == id).unwrap_or(&SoundData::Stop).write(buf, version)?;
            }
        } else {
            buf.write_string("stop");
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let server_sound_handle = i64::read(buf, version)?;
        let changes = if version >= 2225 {
            buf.read_unsigned_var_int()?;
            vec![SoundData::read(buf, version)?]
        } else if version >= 2168 {
            let mut changes = Vec::new();
            for id in 0..=6 {
                let change = SoundData::read(buf, version)?;
                if id != 0 && change.id() == id {
                    changes.push(change);
                }
            }
            changes
        } else {
            buf.read_string()?;
            vec![SoundData::Stop]
        };
        Ok(Self { server_sound_handle, changes })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(change: SoundData, version: i32) -> Vec<u8> {
        let packet = ClientboundUpdateSoundDataPacket { server_sound_handle: 1, changes: vec![change] };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        assert_eq!(ClientboundUpdateSoundDataPacket::deserialize(&mut buf.clone().freeze(), version).unwrap(), packet);
        buf[8..].to_vec()
    }

    #[test]
    fn a_change_has_its_id_in_front() {
        assert_eq!(bytes(SoundData::Stop, 1001), b"\x04stop");
        assert_eq!(bytes(SoundData::SetPitch(1.0), 2168), [0, 0, 2, 0, 0, 0x80, 0x3f, 0, 0, 0, 0]);
        let fade = SoundData::Fade { duration: 1.0, target_volume: 0.0 };
        assert_eq!(bytes(fade, 2225), [3, 3, 0, 0, 0x80, 0x3f, 0, 0, 0, 0]);
    }
}
