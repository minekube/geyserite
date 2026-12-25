//! SetScore packet for scoreboard score updates
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetScorePacket.java
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/SetScoreSerializer_v291.java
//!
//! Packet ID: 108

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Action type for score updates
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ScoreAction {
    /// Set/update a score
    #[default]
    Set = 0,
    /// Remove a score
    Remove = 1,
}

impl ScoreAction {
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => ScoreAction::Set,
            1 => ScoreAction::Remove,
            _ => ScoreAction::Set,
        }
    }
}

/// Type of scorer (who owns the score)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ScorerType {
    /// Invalid scorer
    #[default]
    Invalid = 0,
    /// Player scorer
    Player = 1,
    /// Entity scorer
    Entity = 2,
    /// Fake scorer (custom name, not an entity)
    Fake = 3,
}

impl ScorerType {
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => ScorerType::Invalid,
            1 => ScorerType::Player,
            2 => ScorerType::Entity,
            3 => ScorerType::Fake,
            _ => ScorerType::Invalid,
        }
    }
}

/// Score information for a single entry
#[derive(Debug, Clone, Default)]
pub struct ScoreInfo {
    /// Unique ID for this score entry
    pub scoreboard_id: i64,
    /// Objective this score belongs to
    pub objective_id: String,
    /// The score value
    pub score: i32,
    /// Type of scorer
    pub scorer_type: ScorerType,
    /// Entity ID (for Player/Entity types)
    pub entity_id: i64,
    /// Name (for Fake type)
    pub name: String,
}

impl ScoreInfo {
    /// Create a score info for removal (minimal data)
    pub fn for_removal(scoreboard_id: i64, objective_id: String, score: i32) -> Self {
        Self {
            scoreboard_id,
            objective_id,
            score,
            scorer_type: ScorerType::Invalid,
            entity_id: -1,
            name: String::new(),
        }
    }

    /// Create a score info for a fake scorer (custom name)
    pub fn for_fake(scoreboard_id: i64, objective_id: String, score: i32, name: String) -> Self {
        Self {
            scoreboard_id,
            objective_id,
            score,
            scorer_type: ScorerType::Fake,
            entity_id: -1,
            name,
        }
    }

    /// Create a score info for a player/entity
    pub fn for_entity(
        scoreboard_id: i64,
        objective_id: String,
        score: i32,
        scorer_type: ScorerType,
        entity_id: i64,
    ) -> Self {
        Self {
            scoreboard_id,
            objective_id,
            score,
            scorer_type,
            entity_id,
            name: String::new(),
        }
    }
}

/// SetScore packet - updates scoreboard scores
///
/// Packet ID: 108
#[derive(Debug, Clone, Default)]
pub struct SetScorePacket {
    /// Action type (set or remove)
    pub action: ScoreAction,
    /// Score entries
    pub infos: Vec<ScoreInfo>,
}

impl SetScorePacket {
    pub fn new(action: ScoreAction, infos: Vec<ScoreInfo>) -> Self {
        Self { action, infos }
    }

    /// Create a packet to set scores
    pub fn set(infos: Vec<ScoreInfo>) -> Self {
        Self {
            action: ScoreAction::Set,
            infos,
        }
    }

    /// Create a packet to remove scores
    pub fn remove(infos: Vec<ScoreInfo>) -> Self {
        Self {
            action: ScoreAction::Remove,
            infos,
        }
    }
}

impl BedrockPacket for SetScorePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::SetScore
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Wire names written alongside each entry's type ordinal at v2168+
/// (`SetScoreSerializer_v2168.TYPES`), indexed by [`ScorerType`]'s ordinal. Read back and
/// discarded by the real deserializer; kept only for exact byte parity.
const SET_SCORE_V2168_TYPE_NAMES: [&str; 4] =
    ["remove", "changeplayer", "changeentity", "changefakeplayer"];

impl SetScorePacket {
    pub const PACKET_ID: u32 = 108;
}

impl VersionedPacket for SetScorePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 2168 {
            return self.serialize_v2168(buf, version == 2168);
        }

        // Action type
        buf.put_u8(self.action as u8);

        // Array length as unsigned varint
        buf.write_unsigned_var_int(self.infos.len() as u32);

        // Score entries
        for info in &self.infos {
            // Scoreboard ID as signed varlong (zigzag)
            buf.write_var_long(info.scoreboard_id);
            // Objective ID as string
            buf.write_string(&info.objective_id);
            // Score as little-endian i32
            buf.put_i32_le(info.score);

            // Additional data only for SET action
            if self.action == ScoreAction::Set {
                buf.put_u8(info.scorer_type as u8);
                match info.scorer_type {
                    ScorerType::Player | ScorerType::Entity => {
                        buf.write_var_long(info.entity_id);
                    }
                    ScorerType::Fake => {
                        buf.write_string(&info.name);
                    }
                    ScorerType::Invalid => {
                        // No additional data
                    }
                }
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError>
    where
        Self: Sized,
    {
        if version >= 2168 {
            return Self::deserialize_v2168(buf, version == 2168);
        }

        if !buf.has_remaining() {
            return Err(ProtocolError::BufferUnderflow);
        }

        let action = ScoreAction::from_u8(buf.get_u8());

        let count = buf.read_unsigned_var_int()? as usize;
        let mut infos = Vec::with_capacity(count);

        for _ in 0..count {
            let scoreboard_id = buf.read_var_long()?;
            let objective_id = buf.read_string()?;

            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let score = buf.get_i32_le();

            let (scorer_type, entity_id, name) = if action == ScoreAction::Set {
                if !buf.has_remaining() {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let scorer_type = ScorerType::from_u8(buf.get_u8());

                match scorer_type {
                    ScorerType::Player | ScorerType::Entity => {
                        let entity_id = buf.read_var_long()?;
                        (scorer_type, entity_id, String::new())
                    }
                    ScorerType::Fake => {
                        let name = buf.read_string()?;
                        (scorer_type, -1, name)
                    }
                    ScorerType::Invalid => (scorer_type, -1, String::new()),
                }
            } else {
                (ScorerType::Invalid, -1, String::new())
            };

            infos.push(ScoreInfo {
                scoreboard_id,
                objective_id,
                score,
                scorer_type,
                entity_id,
                name,
            });
        }

        Ok(Self { action, infos })
    }
}

impl SetScorePacket {
    /// v2168 (`SetScoreSerializer_v2168`) removes the packet-level `action` field entirely
    /// (deprecated in Java); each entry's own `scorer_type` now drives serialization, so a
    /// single packet can mix `Invalid` (removal) and `Player`/`Entity`/`Fake` (set) entries.
    /// Geyser registers `Bedrock_v2168_hotfix4.CODEC` for protocol 2168, but
    /// Cloudburst's v2169 codec inherits the *plain* `Bedrock_v2168.CODEC`.
    /// The hotfix adds one inner presence boolean for an `Invalid` entry's
    /// optional objective ID. The negotiated number is therefore the complete
    /// wire boundary: exactly 2168 is hotfix4, while 2169+ returns to plain
    /// v2168 layout.
    fn serialize_v2168(&self, buf: &mut BytesMut, hotfix4: bool) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.infos.len() as u32);

        for info in &self.infos {
            buf.write_unsigned_var_int(info.scorer_type as u32);
            buf.write_string(SET_SCORE_V2168_TYPE_NAMES[info.scorer_type as usize]);
            buf.write_var_long(info.scoreboard_id);

            match info.scorer_type {
                ScorerType::Invalid => {
                    let has_objective = !info.objective_id.is_empty();
                    buf.write_bool(has_objective);
                    if has_objective {
                        if hotfix4 {
                            // `SetScoreSerializer_v2168_hotfix4` wraps the
                            // inherited optional string in a second optional.
                            buf.write_bool(true);
                        }
                        buf.write_string(&info.objective_id);
                    }
                }
                ScorerType::Player | ScorerType::Entity => {
                    let objective_id = if info.objective_id.is_empty() {
                        " "
                    } else {
                        &info.objective_id
                    };
                    buf.write_string(objective_id);
                    buf.put_i32_le(info.score);
                    buf.write_var_long(info.entity_id);
                }
                ScorerType::Fake => {
                    let objective_id = if info.objective_id.is_empty() {
                        " "
                    } else {
                        &info.objective_id
                    };
                    buf.write_string(objective_id);
                    buf.put_i32_le(info.score);
                    let name = if info.name.is_empty() { " " } else { &info.name };
                    buf.write_string(name);
                }
            }
        }

        Ok(())
    }

    fn deserialize_v2168(buf: &mut Bytes, hotfix4: bool) -> Result<Self, ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;
        let mut infos = Vec::with_capacity(count.min(4096));

        for _ in 0..count {
            let type_ordinal = buf.read_unsigned_var_int()? as u8;
            let scorer_type = ScorerType::from_u8(type_ordinal);
            let _type_name = buf.read_string()?;

            let scoreboard_id = buf.read_var_long()?;

            let (objective_id, score, entity_id, name) = match scorer_type {
                ScorerType::Invalid => {
                    let outer_present = buf.read_bool()?;
                    let objective_id = if outer_present
                        && (!hotfix4 || buf.read_bool()?)
                    {
                        buf.read_string()?
                    } else {
                        String::new()
                    };
                    (objective_id, 0, -1, String::new())
                }
                ScorerType::Player | ScorerType::Entity => {
                    let objective_id = buf.read_string()?;
                    if buf.remaining() < 4 {
                        return Err(ProtocolError::BufferUnderflow);
                    }
                    let score = buf.get_i32_le();
                    let entity_id = buf.read_var_long()?;
                    (objective_id, score, entity_id, String::new())
                }
                ScorerType::Fake => {
                    let objective_id = buf.read_string()?;
                    if buf.remaining() < 4 {
                        return Err(ProtocolError::BufferUnderflow);
                    }
                    let score = buf.get_i32_le();
                    let name = buf.read_string()?;
                    (objective_id, score, -1, name)
                }
            };

            infos.push(ScoreInfo {
                scoreboard_id,
                objective_id,
                score,
                scorer_type,
                entity_id,
                name,
            });
        }

        // v2168 has no packet-level action; kept at its default (`Set`) for the deprecated
        // field's sake, since every entry's own `scorer_type` is now authoritative.
        Ok(Self {
            action: ScoreAction::Set,
            infos,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_score_roundtrip() {
        let packet = SetScorePacket::set(vec![
            ScoreInfo::for_fake(1, "test_obj".to_string(), 100, "Player1".to_string()),
            ScoreInfo::for_entity(2, "test_obj".to_string(), 50, ScorerType::Player, 12345),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 786).unwrap();

        let mut bytes = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut bytes, 786).unwrap();

        assert_eq!(decoded.action, ScoreAction::Set);
        assert_eq!(decoded.infos.len(), 2);
        assert_eq!(decoded.infos[0].name, "Player1");
        assert_eq!(decoded.infos[1].entity_id, 12345);
    }

    #[test]
    fn test_remove_score_roundtrip() {
        let packet = SetScorePacket::remove(vec![
            ScoreInfo::for_removal(1, "test_obj".to_string(), 100),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 786).unwrap();

        let mut bytes = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut bytes, 786).unwrap();

        assert_eq!(decoded.action, ScoreAction::Remove);
        assert_eq!(decoded.infos.len(), 1);
        assert_eq!(decoded.infos[0].scoreboard_id, 1);
    }

    #[test]
    fn test_roundtrip_v2168_mixes_removal_and_set_in_one_packet() {
        // v2168 has no packet-level action; a single packet can mix an Invalid (removal)
        // entry with Player/Entity/Fake (set) entries, driven purely by each entry's own
        // `scorer_type`.
        let packet = SetScorePacket::new(
            ScoreAction::Set,
            vec![
                ScoreInfo::for_removal(1, "obj".to_string(), 0),
                ScoreInfo::for_entity(2, "obj".to_string(), 50, ScorerType::Player, 12345),
                ScoreInfo::for_entity(3, "obj".to_string(), 60, ScorerType::Entity, 999),
                ScoreInfo::for_fake(4, "obj".to_string(), 70, "Fakey".to_string()),
            ],
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut bytes = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut bytes, 2168).unwrap();
        assert!(bytes.is_empty());

        assert_eq!(decoded.infos.len(), 4);
        assert_eq!(decoded.infos[0].scorer_type, ScorerType::Invalid);
        assert_eq!(decoded.infos[0].objective_id, "obj");
        assert_eq!(decoded.infos[1].scorer_type, ScorerType::Player);
        assert_eq!(decoded.infos[1].entity_id, 12345);
        assert_eq!(decoded.infos[1].score, 50);
        assert_eq!(decoded.infos[2].scorer_type, ScorerType::Entity);
        assert_eq!(decoded.infos[2].entity_id, 999);
        assert_eq!(decoded.infos[3].scorer_type, ScorerType::Fake);
        assert_eq!(decoded.infos[3].name, "Fakey");
        assert_eq!(decoded.infos[3].score, 70);
    }

    #[test]
    fn test_roundtrip_v2168_invalid_entry_with_empty_objective() {
        let packet = SetScorePacket::new(
            ScoreAction::Remove,
            vec![ScoreInfo::for_removal(9, String::new(), 0)],
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut bytes = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut bytes, 2168).unwrap();
        assert!(bytes.is_empty());

        assert_eq!(decoded.infos[0].scoreboard_id, 9);
        assert_eq!(decoded.infos[0].objective_id, "");
        assert_eq!(decoded.infos[0].scorer_type, ScorerType::Invalid);
    }

    #[test]
    fn v2168_hotfix4_invalid_objective_has_the_extra_inner_presence_boolean() {
        // Cloudburst SetScoreSerializer_v2168_hotfix4 writes, in order:
        // array length, type, type name, scoreboard ID, outer optional bool,
        // inner optional bool, objective string. The current Geyser pin uses
        // this codec for every negotiated v2168 client.
        let packet = SetScorePacket::new(
            ScoreAction::Remove,
            vec![ScoreInfo::for_removal(1, "obj".to_owned(), 0)],
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();
        assert_eq!(
            &buf[..],
            &[1, 0, 6, b'r', b'e', b'm', b'o', b'v', b'e', 2, 1, 1, 3, b'o', b'b', b'j']
        );

        let mut bytes = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut bytes, 2168).unwrap();
        assert!(bytes.is_empty());
        assert_eq!(decoded.infos[0].objective_id, "obj");
    }

    #[test]
    fn v2169_returns_to_plain_v2168_invalid_objective_layout() {
        // Bedrock_v2169 is built from the plain Bedrock_v2168.CODEC, not its
        // hotfix4 variant. The extra inner presence boolean must therefore not
        // leak across the new negotiated protocol boundary.
        let packet = SetScorePacket::new(
            ScoreAction::Remove,
            vec![ScoreInfo::for_removal(1, "obj".to_owned(), 0)],
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(
            &buf[..],
            &[1, 0, 6, b'r', b'e', b'm', b'o', b'v', b'e', 2, 1, 3, b'o', b'b', b'j']
        );

        let mut bytes = buf.freeze();
        let decoded = SetScorePacket::deserialize(&mut bytes, 2169).unwrap();
        assert!(bytes.is_empty());
        assert_eq!(decoded.infos[0].objective_id, "obj");
    }
}
