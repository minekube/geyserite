//! Game rules changed packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/GameRulesChangedPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/GameRulesChangedPacket.java
//!
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/GameRulesChangedSerializer_v291.java
//!
//! Packet ID: 72
//!
//! Tier 2 packet: Requires manual implementation for polymorphic game rule values.

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Game rule value types
#[derive(Debug, Clone, PartialEq)]
pub enum GameRuleValue {
    /// Boolean game rule (type ID 1)
    Bool(bool),
    /// Integer game rule (type ID 2)
    Int(u32),
    /// Float game rule (type ID 3)
    Float(f32),
}

impl GameRuleValue {
    /// Get the type ID for this value
    pub fn type_id(&self) -> u32 {
        match self {
            GameRuleValue::Bool(_) => 1,
            GameRuleValue::Int(_) => 2,
            GameRuleValue::Float(_) => 3,
        }
    }
}

impl Default for GameRuleValue {
    fn default() -> Self {
        GameRuleValue::Bool(false)
    }
}

/// A game rule with its name and value
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/GameRuleData.java
#[derive(Debug, Clone, Default)]
pub struct GameRuleData {
    /// The name of the game rule
    pub name: String,
    /// Whether the rule can be edited by players
    pub editable: bool,
    /// The value of the game rule
    pub value: GameRuleValue,
}

impl GameRuleData {
    /// Create a new boolean game rule
    pub fn bool_rule(name: impl Into<String>, value: bool) -> Self {
        Self {
            name: name.into(),
            editable: false,
            value: GameRuleValue::Bool(value),
        }
    }

    /// Create a new integer game rule
    pub fn int_rule(name: impl Into<String>, value: u32) -> Self {
        Self {
            name: name.into(),
            editable: false,
            value: GameRuleValue::Int(value),
        }
    }

    /// Create a new float game rule
    pub fn float_rule(name: impl Into<String>, value: f32) -> Self {
        Self {
            name: name.into(),
            editable: false,
            value: GameRuleValue::Float(value),
        }
    }

    /// Create a boolean game rule with editable flag
    pub fn bool_rule_editable(name: impl Into<String>, value: bool, editable: bool) -> Self {
        Self {
            name: name.into(),
            editable,
            value: GameRuleValue::Bool(value),
        }
    }
}

/// Packet ID: 72
///
/// Sent to synchronize game rule changes with the client.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/GameRulesChangedPacket.java
#[derive(Debug, Clone, Default)]
pub struct GameRulesChangedPacket {
    /// List of game rules to sync
    pub game_rules: Vec<GameRuleData>,
}

impl GameRulesChangedPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 72;

    /// Create a new empty GameRulesChangedPacket
    pub fn new() -> Self {
        Self {
            game_rules: Vec::new(),
        }
    }

    /// Create a GameRulesChangedPacket with the given rules
    pub fn with_rules(game_rules: Vec<GameRuleData>) -> Self {
        Self { game_rules }
    }
}

impl BedrockPacket for GameRulesChangedPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::GameRulesChanged
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for GameRulesChangedPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Write array length
        buf.write_unsigned_var_int(self.game_rules.len() as u32);

        // Write each game rule
        for rule in &self.game_rules {
            // Name
            buf.write_string(&rule.name);

            // Editable flag
            buf.write_bool(rule.editable);

            // Type ID
            buf.write_unsigned_var_int(rule.value.type_id());

            // Value based on type
            match &rule.value {
                GameRuleValue::Bool(v) => buf.write_bool(*v),
                GameRuleValue::Int(v) => buf.write_unsigned_var_int(*v),
                GameRuleValue::Float(v) => buf.write_float_le(*v),
            }
        }

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Read array length
        let count = buf.read_unsigned_var_int()? as usize;
        let mut game_rules = Vec::with_capacity(count);

        // Read each game rule
        for _ in 0..count {
            // Name
            let name = buf.read_string()?;

            // Editable flag
            let editable = buf.read_bool()?;

            // Type ID
            let type_id = buf.read_unsigned_var_int()?;

            // Value based on type
            let value = match type_id {
                1 => GameRuleValue::Bool(buf.read_bool()?),
                2 => GameRuleValue::Int(buf.read_unsigned_var_int()?),
                3 => GameRuleValue::Float(buf.read_float_le()?),
                _ => return Err(ProtocolError::DeserializeError(
                    format!("Invalid game rule type: {type_id}")
                )),
            };

            game_rules.push(GameRuleData {
                name,
                editable,
                value,
            });
        }

        Ok(Self { game_rules })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty() {
        let original = GameRulesChangedPacket::new();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = GameRulesChangedPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.game_rules.is_empty());
    }

    #[test]
    fn test_roundtrip_bool_rule() {
        let original = GameRulesChangedPacket::with_rules(vec![
            GameRuleData::bool_rule("pvp", true),
        ]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = GameRulesChangedPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.game_rules.len(), 1);
        assert_eq!(decoded.game_rules[0].name, "pvp");
        assert_eq!(decoded.game_rules[0].value, GameRuleValue::Bool(true));
    }

    #[test]
    fn test_roundtrip_int_rule() {
        let original = GameRulesChangedPacket::with_rules(vec![
            GameRuleData::int_rule("maxCommandChainLength", 65536),
        ]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = GameRulesChangedPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.game_rules.len(), 1);
        assert_eq!(decoded.game_rules[0].name, "maxCommandChainLength");
        assert_eq!(decoded.game_rules[0].value, GameRuleValue::Int(65536));
    }

    #[test]
    fn test_roundtrip_float_rule() {
        let original = GameRulesChangedPacket::with_rules(vec![
            GameRuleData::float_rule("randomTickSpeed", 3.0),
        ]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = GameRulesChangedPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.game_rules.len(), 1);
        assert_eq!(decoded.game_rules[0].name, "randomTickSpeed");
        if let GameRuleValue::Float(v) = decoded.game_rules[0].value {
            assert!((v - 3.0).abs() < f32::EPSILON);
        } else {
            panic!("Expected float value");
        }
    }

    #[test]
    fn test_roundtrip_multiple_rules() {
        let original = GameRulesChangedPacket::with_rules(vec![
            GameRuleData::bool_rule_editable("doDaylightCycle", true, true),
            GameRuleData::bool_rule("doFireTick", false),
            GameRuleData::int_rule("maxCommandChainLength", 100),
            GameRuleData::float_rule("randomTickSpeed", 1.5),
        ]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = GameRulesChangedPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.game_rules.len(), 4);
        assert_eq!(decoded.game_rules[0].name, "doDaylightCycle");
        assert!(decoded.game_rules[0].editable);
        assert_eq!(decoded.game_rules[1].name, "doFireTick");
        assert!(!decoded.game_rules[1].editable);
    }
}
