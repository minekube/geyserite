//! Game rules changed packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/GameRulesChangedPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/GameRulesChangedPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum GameRuleValue {
    #[id(1)]
    Bool(bool),
    #[id(2)]
    Int(u32),
    #[id(3)]
    Float(f32),
}

#[derive(Debug, Clone, PartialEq, Wire)]
pub struct GameRuleData {
    pub name: String,
    /// Whether players can change it
    pub editable: bool,
    pub value: GameRuleValue,
}

impl GameRuleData {
    pub fn bool_rule(name: impl Into<String>, value: bool) -> Self {
        Self { name: name.into(), editable: false, value: GameRuleValue::Bool(value) }
    }

    pub fn int_rule(name: impl Into<String>, value: u32) -> Self {
        Self { name: name.into(), editable: false, value: GameRuleValue::Int(value) }
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 72, internal = true)]
pub struct GameRulesChangedPacket {
    pub game_rules: Vec<GameRuleData>,
}

#[cfg(test)]
mod tests {
    use bytes::BytesMut;

    use super::*;
    use crate::packet::VersionedPacket;

    #[test]
    fn numbers_have_four_bytes() {
        let packet = GameRulesChangedPacket {
            game_rules: vec![
                GameRuleData::bool_rule("b", true),
                GameRuleData::int_rule("i", 7),
                GameRuleData { name: "f".into(), editable: true, value: GameRuleValue::Float(1.0) },
            ],
        };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 924).unwrap();
        assert_eq!(&buf[..], b"\x03\x01b\0\x01\x01\x01i\0\x02\x07\0\0\0\x01f\x01\x03\0\0\x80\x3f");
        assert_eq!(GameRulesChangedPacket::deserialize(&mut buf.freeze(), 924).unwrap(), packet);
    }
}
