//! Packets introduced by the v975 and v1001 Bedrock codecs.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/{ServerStoreInfoPacket,ServerPresenceInfoPacket,ClientboundUpdateSoundDataPacket,SendPartyDestinationCookiePacket,PartyDestinationCookieResponsePacket}.java
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

macro_rules! bedrock_packet {
    ($packet:ident, $id:expr, $kind:ident) => {
        impl BedrockPacket for $packet {
            fn packet_type(&self) -> BedrockPacketType {
                BedrockPacketType::$kind
            }
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }
        impl $packet {
            pub const PACKET_ID: u32 = $id;
        }
    };
}

/// Store entry point configuration carried by `ServerStoreInfoPacket`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClientStoreEntrypointConfiguration {
    pub store_id: String,
    pub store_name: String,
}

/// Packet ID 346, introduced in v975.
#[derive(Debug, Clone, Default)]
pub struct ServerStoreInfoPacket {
    pub store: Option<ClientStoreEntrypointConfiguration>,
}
bedrock_packet!(ServerStoreInfoPacket, 346, ServerStoreInfo);
impl VersionedPacket for ServerStoreInfoPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        match &self.store {
            Some(store) => {
                buf.write_bool(true);
                buf.write_string(&store.store_id);
                buf.write_string(&store.store_name);
            }
            None => buf.write_bool(false),
        }
        Ok(())
    }
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let store = if buf.read_bool()? {
            Some(ClientStoreEntrypointConfiguration {
                store_id: buf.read_string()?,
                store_name: buf.read_string()?,
            })
        } else {
            None
        };
        Ok(Self { store })
    }
}

/// Presence configuration carried by `ServerPresenceInfoPacket` at v975.
/// At this revision the v944 helper reads/writes only experience and world names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PresenceConfiguration {
    pub experience_name: String,
    pub world_name: String,
}

/// Packet ID 347, introduced in v975.
#[derive(Debug, Clone, Default)]
pub struct ServerPresenceInfoPacket {
    pub presence_configuration: Option<PresenceConfiguration>,
}
bedrock_packet!(ServerPresenceInfoPacket, 347, ServerPresenceInfo);
impl VersionedPacket for ServerPresenceInfoPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        match &self.presence_configuration {
            Some(presence) => {
                buf.write_bool(true);
                buf.write_string(&presence.experience_name);
                buf.write_string(&presence.world_name);
            }
            None => buf.write_bool(false),
        }
        Ok(())
    }
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let presence_configuration = if buf.read_bool()? {
            Some(PresenceConfiguration {
                experience_name: buf.read_string()?,
                world_name: buf.read_string()?,
            })
        } else {
            None
        };
        Ok(Self {
            presence_configuration,
        })
    }
}

/// `StopSoundData` (v2168+): carries no payload beyond its presence.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StopSoundData;

/// `PauseSoundData` (v2168+): carries no payload beyond its presence.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PauseSoundData;

/// `ResumeSoundData` (v2168+): carries no payload beyond its presence.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResumeSoundData;

/// `SetVolumeSoundData` (v2168+).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SetVolumeSoundData {
    pub volume: f32,
}

/// `SetPitchSoundData` (v2168+).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SetPitchSoundData {
    pub pitch: f32,
}

/// `SeekToSoundData` (v2168+).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SeekToSoundData {
    pub seconds: f32,
}

/// `FadeSoundData` (v2168+).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FadeSoundData {
    pub target_volume: f32,
    pub duration: f32,
}

/// Packet ID 348, introduced in v1001.
///
/// v2168 (`ClientboundUpdateSoundDataSerializer_v2168`) deprecates `sound_type` (dropped from
/// the wire entirely, not merely gated) in favor of seven independent bool-prefixed nullable
/// sound-control variants, each also preceded by an always-zero VarInt placeholder.
#[derive(Debug, Clone, Default)]
pub struct ClientboundUpdateSoundDataPacket {
    pub server_sound_handle: i64,
    /// Pre-v2168 only; dropped entirely at v2168.
    pub sound_type: String,
    pub stop: Option<StopSoundData>,
    pub volume: Option<SetVolumeSoundData>,
    pub pitch: Option<SetPitchSoundData>,
    pub fade: Option<FadeSoundData>,
    pub seek_to: Option<SeekToSoundData>,
    pub pause: Option<PauseSoundData>,
    pub resume: Option<ResumeSoundData>,
}
bedrock_packet!(
    ClientboundUpdateSoundDataPacket,
    348,
    ClientboundUpdateSoundData
);
impl VersionedPacket for ClientboundUpdateSoundDataPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }
    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 2168 {
            return self.serialize_v2168(buf);
        }
        buf.write_i64_le(self.server_sound_handle);
        buf.write_string(&self.sound_type);
        Ok(())
    }
    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 2168 {
            return Self::deserialize_v2168(buf);
        }
        Ok(Self {
            server_sound_handle: buf.read_i64_le()?,
            sound_type: buf.read_string()?,
            ..Default::default()
        })
    }
}
impl ClientboundUpdateSoundDataPacket {
    fn serialize_v2168(&self, buf: &mut BytesMut) -> Result<(), ProtocolError> {
        buf.write_i64_le(self.server_sound_handle);

        buf.write_bool(self.stop.is_some());
        if self.stop.is_some() {
            buf.write_unsigned_var_int(0);
        }

        buf.write_bool(self.volume.is_some());
        if let Some(d) = &self.volume {
            buf.write_unsigned_var_int(0);
            buf.put_f32_le(d.volume);
        }

        buf.write_bool(self.pitch.is_some());
        if let Some(d) = &self.pitch {
            buf.write_unsigned_var_int(0);
            buf.put_f32_le(d.pitch);
        }

        buf.write_bool(self.fade.is_some());
        if let Some(d) = &self.fade {
            buf.write_unsigned_var_int(0);
            buf.put_f32_le(d.target_volume);
            buf.put_f32_le(d.duration);
        }

        buf.write_bool(self.seek_to.is_some());
        if let Some(d) = &self.seek_to {
            buf.write_unsigned_var_int(0);
            buf.put_f32_le(d.seconds);
        }

        buf.write_bool(self.pause.is_some());
        if self.pause.is_some() {
            buf.write_unsigned_var_int(0);
        }

        buf.write_bool(self.resume.is_some());
        if self.resume.is_some() {
            buf.write_unsigned_var_int(0);
        }

        Ok(())
    }

    fn deserialize_v2168(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let server_sound_handle = buf.read_i64_le()?;

        let stop = if buf.read_bool()? {
            buf.read_unsigned_var_int()?;
            Some(StopSoundData)
        } else {
            None
        };

        let volume = if buf.read_bool()? {
            buf.read_unsigned_var_int()?;
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            Some(SetVolumeSoundData { volume: buf.get_f32_le() })
        } else {
            None
        };

        let pitch = if buf.read_bool()? {
            buf.read_unsigned_var_int()?;
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            Some(SetPitchSoundData { pitch: buf.get_f32_le() })
        } else {
            None
        };

        let fade = if buf.read_bool()? {
            buf.read_unsigned_var_int()?;
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            Some(FadeSoundData {
                target_volume: buf.get_f32_le(),
                duration: buf.get_f32_le(),
            })
        } else {
            None
        };

        let seek_to = if buf.read_bool()? {
            buf.read_unsigned_var_int()?;
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            Some(SeekToSoundData { seconds: buf.get_f32_le() })
        } else {
            None
        };

        let pause = if buf.read_bool()? {
            buf.read_unsigned_var_int()?;
            Some(PauseSoundData)
        } else {
            None
        };

        let resume = if buf.read_bool()? {
            buf.read_unsigned_var_int()?;
            Some(ResumeSoundData)
        } else {
            None
        };

        Ok(Self {
            server_sound_handle,
            sound_type: String::new(),
            stop,
            volume,
            pitch,
            fade,
            seek_to,
            pause,
            resume,
        })
    }
}

/// Party-destination cookie intent. Wire names match the Java enum exactly.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PartyDestinationIntent {
    #[default]
    Notify,
    OptIn,
    OptOut,
}
impl PartyDestinationIntent {
    fn wire_name(self) -> &'static str {
        match self {
            Self::Notify => "notify",
            Self::OptIn => "optin",
            Self::OptOut => "optout",
        }
    }
    fn from_wire_name(name: &str) -> Result<Self, ProtocolError> {
        match name {
            "notify" => Ok(Self::Notify),
            "optin" => Ok(Self::OptIn),
            "optout" => Ok(Self::OptOut),
            _ => Err(ProtocolError::DeserializeError(format!(
                "unknown party destination intent: {name}"
            ))),
        }
    }
}

/// Packet ID 349, introduced in v1001.
#[derive(Debug, Clone, Default)]
pub struct SendPartyDestinationCookiePacket {
    pub cookie: String,
    pub intent: PartyDestinationIntent,
    pub destination_name: String,
}
bedrock_packet!(
    SendPartyDestinationCookiePacket,
    349,
    SendPartyDestinationCookie
);
impl VersionedPacket for SendPartyDestinationCookiePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_string(&self.cookie);
        buf.write_string(self.intent.wire_name());
        buf.write_string(&self.destination_name);
        Ok(())
    }
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            cookie: buf.read_string()?,
            intent: PartyDestinationIntent::from_wire_name(&buf.read_string()?)?,
            destination_name: buf.read_string()?,
        })
    }
}

/// Packet ID 350, introduced in v1001.
#[derive(Debug, Clone, Default)]
pub struct PartyDestinationCookieResponsePacket {
    pub cookie: String,
    pub accepted: bool,
}
bedrock_packet!(
    PartyDestinationCookieResponsePacket,
    350,
    PartyDestinationCookieResponse
);
impl VersionedPacket for PartyDestinationCookieResponsePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_string(&self.cookie);
        buf.write_bool(self.accepted);
        Ok(())
    }
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            cookie: buf.read_string()?,
            accepted: buf.read_bool()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn assert_roundtrip<P: VersionedPacket>(packet: P, version: i32, check: impl FnOnce(P)) {
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        check(P::deserialize(&mut buf.freeze(), version).unwrap());
    }
    #[test]
    fn v975_packets_roundtrip() {
        assert_roundtrip(
            ServerStoreInfoPacket {
                store: Some(ClientStoreEntrypointConfiguration {
                    store_id: "id".into(),
                    store_name: "name".into(),
                }),
            },
            975,
            |p| assert_eq!(p.store.unwrap().store_name, "name"),
        );
        assert_roundtrip(
            ServerPresenceInfoPacket {
                presence_configuration: Some(PresenceConfiguration {
                    experience_name: "experience".into(),
                    world_name: "world".into(),
                }),
            },
            975,
            |p| assert_eq!(p.presence_configuration.unwrap().world_name, "world"),
        );
    }
    #[test]
    fn v1001_packets_roundtrip() {
        assert_roundtrip(
            ClientboundUpdateSoundDataPacket {
                server_sound_handle: 9,
                sound_type: "pause".into(),
                ..Default::default()
            },
            1001,
            |p| assert_eq!(p.server_sound_handle, 9),
        );
        assert_roundtrip(
            SendPartyDestinationCookiePacket {
                cookie: "c".into(),
                intent: PartyDestinationIntent::OptIn,
                destination_name: "d".into(),
            },
            1001,
            |p| assert_eq!(p.intent, PartyDestinationIntent::OptIn),
        );
        assert_roundtrip(
            PartyDestinationCookieResponsePacket {
                cookie: "c".into(),
                accepted: true,
            },
            1001,
            |p| assert!(p.accepted),
        );
    }

    #[test]
    fn v2168_sound_data_drops_type_uses_variants() {
        assert_roundtrip(
            ClientboundUpdateSoundDataPacket {
                server_sound_handle: 42,
                sound_type: "ignored-at-v2168".into(),
                fade: Some(FadeSoundData {
                    target_volume: 0.5,
                    duration: 2.0,
                }),
                seek_to: Some(SeekToSoundData { seconds: 3.5 }),
                pause: Some(PauseSoundData),
                ..Default::default()
            },
            2168,
            |p| {
                assert_eq!(p.server_sound_handle, 42);
                assert_eq!(p.sound_type, "");
                assert!(p.stop.is_none());
                assert!(p.volume.is_none());
                assert!(p.pitch.is_none());
                assert_eq!(
                    p.fade,
                    Some(FadeSoundData {
                        target_volume: 0.5,
                        duration: 2.0
                    })
                );
                assert_eq!(p.seek_to, Some(SeekToSoundData { seconds: 3.5 }));
                assert_eq!(p.pause, Some(PauseSoundData));
                assert!(p.resume.is_none());
            },
        );
    }

    #[test]
    fn v2168_sound_data_all_variants_absent() {
        assert_roundtrip(
            ClientboundUpdateSoundDataPacket {
                server_sound_handle: 1,
                ..Default::default()
            },
            2168,
            |p| {
                assert!(p.stop.is_none());
                assert!(p.volume.is_none());
                assert!(p.pitch.is_none());
                assert!(p.fade.is_none());
                assert!(p.seek_to.is_none());
                assert!(p.pause.is_none());
                assert!(p.resume.is_none());
            },
        );
    }

    #[test]
    fn v2168_sound_data_stop_volume_pitch_resume() {
        assert_roundtrip(
            ClientboundUpdateSoundDataPacket {
                server_sound_handle: 7,
                stop: Some(StopSoundData),
                volume: Some(SetVolumeSoundData { volume: 0.8 }),
                pitch: Some(SetPitchSoundData { pitch: 1.2 }),
                resume: Some(ResumeSoundData),
                ..Default::default()
            },
            2168,
            |p| {
                assert_eq!(p.stop, Some(StopSoundData));
                assert_eq!(p.volume, Some(SetVolumeSoundData { volume: 0.8 }));
                assert_eq!(p.pitch, Some(SetPitchSoundData { pitch: 1.2 }));
                assert!(p.fade.is_none());
                assert!(p.seek_to.is_none());
                assert!(p.pause.is_none());
                assert_eq!(p.resume, Some(ResumeSoundData));
            },
        );
    }
}
