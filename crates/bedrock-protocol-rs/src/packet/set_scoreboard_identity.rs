//! Set scoreboard identity packet.
//!
//! Associates (or removes the association of) a scoreboard entry with a real player/entity, so
//! the client can render the correct name in place of a fake-player placeholder.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetScoreboardIdentityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetScoreboardIdentityPacket.java
//!
//! Packet ID: 112

use bytes::{Bytes, BytesMut};
use std::any::Any;
use uuid::Uuid;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Whether an entry is being associated with a real player/entity, or that association is
/// being removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum SetScoreboardIdentityAction {
    #[default]
    Add = 0,
    Remove = 1,
}

impl SetScoreboardIdentityAction {
    pub fn from_ordinal(ordinal: u8) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Add),
            1 => Some(Self::Remove),
            _ => None,
        }
    }
}

/// One scoreboard identity entry.
///
/// `uuid` is the pre-v2168 identifier (deprecated, but still the only representation before
/// that version); `player_id` is the v2168+ replacement (a raw entity unique ID rather than a
/// player UUID).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetScoreboardIdentityEntry {
    pub scoreboard_id: i64,
    /// Only present pre-v2168, and only meaningful for `Add` entries.
    pub uuid: Option<Uuid>,
    /// Only present at v2168+, and only meaningful for `Add` entries.
    pub player_id: Option<i64>,
}

/// Packet ID: 112
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetScoreboardIdentityPacket.java
#[derive(Debug, Clone, Default)]
pub struct SetScoreboardIdentityPacket {
    pub action: SetScoreboardIdentityAction,
    pub entries: Vec<SetScoreboardIdentityEntry>,
}

impl SetScoreboardIdentityPacket {
    pub const PACKET_ID: u32 = 112;
}

impl BedrockPacket for SetScoreboardIdentityPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for SetScoreboardIdentityPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_u8(self.action as u8);
        buf.write_unsigned_var_int(self.entries.len() as u32);

        for entry in &self.entries {
            buf.write_var_long(entry.scoreboard_id);
            if version >= 2168 {
                // v2168 replaces the plain per-entry UUID with a bool-prefixed optional
                // playerId, present only for Add entries (matches the writer's `action == ADD`
                // predicate).
                let present = self.action == SetScoreboardIdentityAction::Add;
                buf.write_bool(present);
                if present {
                    buf.write_var_long(entry.player_id.unwrap_or(0));
                }
            } else if self.action == SetScoreboardIdentityAction::Add {
                buf.write_uuid(&entry.uuid.unwrap_or_default());
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let action_ordinal = buf.read_u8()?;
        let action = SetScoreboardIdentityAction::from_ordinal(action_ordinal)
            .ok_or(ProtocolError::InvalidEnumValue(action_ordinal as i32))?;

        let count = buf.read_unsigned_var_int()? as usize;
        let mut entries = Vec::with_capacity(count.min(4096));

        for _ in 0..count {
            let scoreboard_id = buf.read_var_long()?;
            let (uuid, player_id) = if version >= 2168 {
                if buf.read_bool()? {
                    (None, Some(buf.read_var_long()?))
                } else {
                    (None, None)
                }
            } else if action == SetScoreboardIdentityAction::Add {
                (Some(buf.read_uuid()?), None)
            } else {
                (None, None)
            };

            entries.push(SetScoreboardIdentityEntry {
                scoreboard_id,
                uuid,
                player_id,
            });
        }

        Ok(Self { action, entries })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291_add() {
        let uuid = Uuid::new_v4();
        let original = SetScoreboardIdentityPacket {
            action: SetScoreboardIdentityAction::Add,
            entries: vec![SetScoreboardIdentityEntry {
                scoreboard_id: 7,
                uuid: Some(uuid),
                player_id: None,
            }],
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetScoreboardIdentityPacket::deserialize(&mut read_buf, 291).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.action, SetScoreboardIdentityAction::Add);
        assert_eq!(decoded.entries[0].scoreboard_id, 7);
        assert_eq!(decoded.entries[0].uuid, Some(uuid));
    }

    #[test]
    fn test_roundtrip_v291_remove() {
        let original = SetScoreboardIdentityPacket {
            action: SetScoreboardIdentityAction::Remove,
            entries: vec![SetScoreboardIdentityEntry {
                scoreboard_id: 9,
                uuid: None,
                player_id: None,
            }],
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetScoreboardIdentityPacket::deserialize(&mut read_buf, 291).unwrap();
        assert!(read_buf.is_empty());
        assert_eq!(decoded.action, SetScoreboardIdentityAction::Remove);
        assert_eq!(decoded.entries[0].scoreboard_id, 9);
    }

    #[test]
    fn test_roundtrip_v2168_add_uses_player_id_not_uuid() {
        let original = SetScoreboardIdentityPacket {
            action: SetScoreboardIdentityAction::Add,
            entries: vec![SetScoreboardIdentityEntry {
                scoreboard_id: 7,
                uuid: None,
                player_id: Some(555),
            }],
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetScoreboardIdentityPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.entries[0].scoreboard_id, 7);
        assert_eq!(decoded.entries[0].player_id, Some(555));
        assert_eq!(decoded.entries[0].uuid, None);
    }

    #[test]
    fn test_roundtrip_v2168_remove_has_no_player_id() {
        let original = SetScoreboardIdentityPacket {
            action: SetScoreboardIdentityAction::Remove,
            entries: vec![SetScoreboardIdentityEntry {
                scoreboard_id: 9,
                uuid: None,
                player_id: None,
            }],
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetScoreboardIdentityPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());
        assert_eq!(decoded.entries[0].player_id, None);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(SetScoreboardIdentityPacket::packet_id(), 112);
        assert_eq!(SetScoreboardIdentityPacket::PACKET_ID, 112);
    }
}
