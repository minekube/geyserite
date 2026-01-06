//! Unlocked recipes packet
//!
//! Sent to inform client about unlocked recipes.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UnlockedRecipesPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UnlockedRecipesPacket.java
//!
//! Packet ID: 199 (since v575)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Action type for unlocked recipes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum UnlockedRecipesAction {
    #[default]
    Empty = 0,
    InitiallyUnlocked = 1,
    NewlyUnlocked = 2,
    RemoveUnlocked = 3,
    RemoveAll = 4,
}

impl TryFrom<i32> for UnlockedRecipesAction {
    type Error = ProtocolError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Empty),
            1 => Ok(Self::InitiallyUnlocked),
            2 => Ok(Self::NewlyUnlocked),
            3 => Ok(Self::RemoveUnlocked),
            4 => Ok(Self::RemoveAll),
            _ => Err(ProtocolError::InvalidEnumValue(value)),
        }
    }
}

/// Packet ID: 199
///
/// Informs the client about recipe unlock status.
/// Wire format changed between v575 (boolean) and v589 (int enum).
///
/// @since v575
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/UnlockedRecipesPacket.java
#[derive(Debug, Clone, Default)]
pub struct UnlockedRecipesPacket {
    /// Action type for the recipe update
    pub action: UnlockedRecipesAction,

    /// List of unlocked recipe identifiers
    pub unlocked_recipes: Vec<String>,
}

impl BedrockPacket for UnlockedRecipesPacket {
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

impl VersionedPacket for UnlockedRecipesPacket {
    fn packet_id() -> u32 {
        199
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 589 {
            // v589+: write action as int LE
            buf.put_i32_le(self.action as i32);
        } else {
            // v575-v588: write as boolean (true = NewlyUnlocked, false = InitiallyUnlocked)
            let is_newly_unlocked = self.action == UnlockedRecipesAction::NewlyUnlocked;
            buf.put_u8(if is_newly_unlocked { 1 } else { 0 });
        }

        // Write recipe array
        buf.write_unsigned_var_int(self.unlocked_recipes.len() as u32);
        for recipe in &self.unlocked_recipes {
            buf.write_string(recipe);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let action = if version >= 589 {
            // v589+: read action as int LE
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            UnlockedRecipesAction::try_from(buf.get_i32_le())?
        } else {
            // v575-v588: read as boolean
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            if buf.get_u8() != 0 {
                UnlockedRecipesAction::NewlyUnlocked
            } else {
                UnlockedRecipesAction::InitiallyUnlocked
            }
        };

        // Read recipe array
        let count = buf.read_unsigned_var_int()? as usize;
        let mut unlocked_recipes = Vec::with_capacity(count.min(1024));
        for _ in 0..count {
            unlocked_recipes.push(buf.read_string()?);
        }

        Ok(Self {
            action,
            unlocked_recipes,
        })
    }
}

impl UnlockedRecipesPacket {
    /// Create a new packet with initial recipes
    pub fn initial(recipes: Vec<String>) -> Self {
        Self {
            action: UnlockedRecipesAction::InitiallyUnlocked,
            unlocked_recipes: recipes,
        }
    }

    /// Create a new packet for newly unlocked recipes
    pub fn newly_unlocked(recipes: Vec<String>) -> Self {
        Self {
            action: UnlockedRecipesAction::NewlyUnlocked,
            unlocked_recipes: recipes,
        }
    }

    /// Create a packet to remove recipes
    pub fn remove(recipes: Vec<String>) -> Self {
        Self {
            action: UnlockedRecipesAction::RemoveUnlocked,
            unlocked_recipes: recipes,
        }
    }

    /// Create a packet to remove all recipes
    pub fn remove_all() -> Self {
        Self {
            action: UnlockedRecipesAction::RemoveAll,
            unlocked_recipes: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unlocked_recipes_v589_roundtrip() {
        let original = UnlockedRecipesPacket::newly_unlocked(vec![
            "minecraft:crafting_table".to_string(),
            "minecraft:furnace".to_string(),
        ]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 589).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UnlockedRecipesPacket::deserialize(&mut read_buf, 589).unwrap();

        assert_eq!(decoded.action, UnlockedRecipesAction::NewlyUnlocked);
        assert_eq!(decoded.unlocked_recipes.len(), 2);
        assert_eq!(decoded.unlocked_recipes[0], "minecraft:crafting_table");
    }

    #[test]
    fn test_unlocked_recipes_v575_roundtrip() {
        let original = UnlockedRecipesPacket::initial(vec!["minecraft:stick".to_string()]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 575).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UnlockedRecipesPacket::deserialize(&mut read_buf, 575).unwrap();

        assert_eq!(decoded.action, UnlockedRecipesAction::InitiallyUnlocked);
        assert_eq!(decoded.unlocked_recipes.len(), 1);
    }

    #[test]
    fn test_remove_all() {
        let original = UnlockedRecipesPacket::remove_all();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 600).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UnlockedRecipesPacket::deserialize(&mut read_buf, 600).unwrap();

        assert_eq!(decoded.action, UnlockedRecipesAction::RemoveAll);
        assert!(decoded.unlocked_recipes.is_empty());
    }
}
