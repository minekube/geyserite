//! Player action packet
//!
//! Sent by the client when the player performs various actions.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerActionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerActionPacket.java
//!
//! Packet ID: 36

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::network_chunk_publisher_update::BlockPos;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Player action types
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/PlayerActionType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum PlayerActionType {
    #[default]
    StartBreak = 0,
    AbortBreak = 1,
    StopBreak = 2,
    GetUpdatedBlock = 3,
    DropItem = 4,
    StartSleep = 5,
    StopSleep = 6,
    Respawn = 7,
    Jump = 8,
    StartSprint = 9,
    StopSprint = 10,
    StartSneak = 11,
    StopSneak = 12,
    DimensionChangeRequestOrCreativeDestroyBlock = 13,
    DimensionChangeSuccess = 14,
    StartGlide = 15,
    StopGlide = 16,
    BuildDenied = 17,
    ContinueBreak = 18,
    ChangeSkin = 19,
    SetEnchantmentSeed = 20,
    StartSwimming = 21,
    StopSwimming = 22,
    StartSpinAttack = 23,
    StopSpinAttack = 24,
    BlockInteract = 25,
    /// @since v428
    BlockPredictDestroy = 26,
    /// @since v428
    BlockContinueDestroy = 27,
    /// @since v527
    StartItemUseOn = 28,
    /// @since v527
    StopItemUseOn = 29,
    /// @since v567
    HandledTeleport = 30,
    /// @since v594
    MissedSwing = 31,
    /// @since v594
    StartCrawling = 32,
    /// @since v594
    StopCrawling = 33,
    /// @since v618
    StartFlying = 34,
    /// @since v618
    StopFlying = 35,
    /// @since v622
    ReceivedServerData = 36,
    /// @since v748
    StartUsingItem = 37,
}

impl TryFrom<i32> for PlayerActionType {
    type Error = ProtocolError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::StartBreak),
            1 => Ok(Self::AbortBreak),
            2 => Ok(Self::StopBreak),
            3 => Ok(Self::GetUpdatedBlock),
            4 => Ok(Self::DropItem),
            5 => Ok(Self::StartSleep),
            6 => Ok(Self::StopSleep),
            7 => Ok(Self::Respawn),
            8 => Ok(Self::Jump),
            9 => Ok(Self::StartSprint),
            10 => Ok(Self::StopSprint),
            11 => Ok(Self::StartSneak),
            12 => Ok(Self::StopSneak),
            13 => Ok(Self::DimensionChangeRequestOrCreativeDestroyBlock),
            14 => Ok(Self::DimensionChangeSuccess),
            15 => Ok(Self::StartGlide),
            16 => Ok(Self::StopGlide),
            17 => Ok(Self::BuildDenied),
            18 => Ok(Self::ContinueBreak),
            19 => Ok(Self::ChangeSkin),
            20 => Ok(Self::SetEnchantmentSeed),
            21 => Ok(Self::StartSwimming),
            22 => Ok(Self::StopSwimming),
            23 => Ok(Self::StartSpinAttack),
            24 => Ok(Self::StopSpinAttack),
            25 => Ok(Self::BlockInteract),
            26 => Ok(Self::BlockPredictDestroy),
            27 => Ok(Self::BlockContinueDestroy),
            28 => Ok(Self::StartItemUseOn),
            29 => Ok(Self::StopItemUseOn),
            30 => Ok(Self::HandledTeleport),
            31 => Ok(Self::MissedSwing),
            32 => Ok(Self::StartCrawling),
            33 => Ok(Self::StopCrawling),
            34 => Ok(Self::StartFlying),
            35 => Ok(Self::StopFlying),
            36 => Ok(Self::ReceivedServerData),
            37 => Ok(Self::StartUsingItem),
            _ => Err(ProtocolError::InvalidEnumValue(value)),
        }
    }
}

/// Packet ID: 36
///
/// Sent by the client when the player performs various actions like
/// breaking blocks, sneaking, sprinting, etc.
///
/// ## Version History
/// - v291: Base format (runtimeEntityId, action, blockPosition, face)
/// - v527: Added resultPosition field
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerActionPacket.java
#[derive(Debug, Clone, Default)]
pub struct PlayerActionPacket {
    /// Runtime entity ID of the player
    pub runtime_entity_id: u64,

    /// The action being performed
    pub action: PlayerActionType,

    /// Block position related to the action
    pub block_position: BlockPos,

    /// Result position (v527+) - target block for certain actions
    pub result_position: BlockPos,

    /// Face of the block (0-5 for down, up, north, south, west, east)
    pub face: i32,
}

impl BedrockPacket for PlayerActionPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::PlayerAction
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for PlayerActionPacket {
    fn packet_id() -> u32 {
        36
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_long(self.runtime_entity_id);
        buf.write_var_int(self.action as i32);

        // Block position: x,z signed VarInt, y unsigned VarInt
        // Matches CloudburstMC helper.writeBlockPosition()
        buf.write_var_int(self.block_position.x);
        buf.write_unsigned_var_int(self.block_position.y as u32);
        buf.write_var_int(self.block_position.z);

        // v527+: result position
        if version >= 527 {
            buf.write_var_int(self.result_position.x);
            buf.write_unsigned_var_int(self.result_position.y as u32);
            buf.write_var_int(self.result_position.z);
        }

        buf.write_var_int(self.face);

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;
        let action = PlayerActionType::try_from(buf.read_var_int()?)?;

        let block_position = BlockPos {
            x: buf.read_var_int()?,
            y: buf.read_unsigned_var_int()? as i32,
            z: buf.read_var_int()?,
        };

        // v527+: result position
        let result_position = if version >= 527 {
            BlockPos {
                x: buf.read_var_int()?,
                y: buf.read_unsigned_var_int()? as i32,
                z: buf.read_var_int()?,
            }
        } else {
            BlockPos::default()
        };

        let face = buf.read_var_int()?;

        Ok(Self {
            runtime_entity_id,
            action,
            block_position,
            result_position,
            face,
        })
    }
}

impl PlayerActionPacket {
    /// Create a new player action packet
    pub fn new(runtime_entity_id: u64, action: PlayerActionType) -> Self {
        Self {
            runtime_entity_id,
            action,
            ..Default::default()
        }
    }

    /// Create an action at a block position
    pub fn at_block(
        runtime_entity_id: u64,
        action: PlayerActionType,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
    ) -> Self {
        Self {
            runtime_entity_id,
            action,
            block_position: BlockPos::new(x, y, z),
            face,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_player_action_roundtrip_v291() {
        let original =
            PlayerActionPacket::at_block(12345, PlayerActionType::StartBreak, 100, 64, -200, 1);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerActionPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.action, PlayerActionType::StartBreak);
        assert_eq!(decoded.block_position.x, 100);
        assert_eq!(decoded.block_position.y, 64);
        assert_eq!(decoded.block_position.z, -200);
        assert_eq!(decoded.face, 1);
    }

    #[test]
    fn test_player_action_roundtrip_v527() {
        let mut original =
            PlayerActionPacket::at_block(12345, PlayerActionType::StartItemUseOn, 10, 20, 30, 2);
        original.result_position = BlockPos::new(11, 21, 31);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 527).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerActionPacket::deserialize(&mut read_buf, 527).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.action, PlayerActionType::StartItemUseOn);
        assert_eq!(decoded.result_position.x, 11);
        assert_eq!(decoded.result_position.y, 21);
        assert_eq!(decoded.result_position.z, 31);
    }

    #[test]
    fn test_simple_actions() {
        let jump = PlayerActionPacket::new(1, PlayerActionType::Jump);
        assert_eq!(jump.action, PlayerActionType::Jump);

        let sprint = PlayerActionPacket::new(1, PlayerActionType::StartSprint);
        assert_eq!(sprint.action, PlayerActionType::StartSprint);
    }
}
