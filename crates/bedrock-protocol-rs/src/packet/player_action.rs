//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerActionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerActionPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum PlayerActionType {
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
        BlockPredictDestroy = 26,
        BlockContinueDestroy = 27,
        StartItemUseOn = 28,
        StopItemUseOn = 29,
        HandledTeleport = 30,
        MissedSwing = 31,
        StartCrawling = 32,
        StopCrawling = 33,
        StartFlying = 34,
        StopFlying = 35,
        ReceivedServerData = 36,
        StartUsingItem = 37,
        SwapOffhand = 38,
        Count = 39,
    }
}


/// An action of a player that isn't a movement
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 36, internal = true)]
pub struct PlayerActionPacket {
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    #[wire(VarInt)]
    pub action: PlayerActionType,
    #[wire(BlockPos)]
    pub block_position: Vector3i,
    #[wire(BlockPos)]
    pub result_position: Vector3i,
    pub face: i32,
}

impl PlayerActionPacket {
    pub fn new(runtime_entity_id: u64, action: PlayerActionType) -> Self {
        Self { runtime_entity_id, action, ..Self::default() }
    }

    pub fn at_block(runtime_entity_id: u64, action: PlayerActionType, x: i32, y: i32, z: i32, face: i32) -> Self {
        Self { runtime_entity_id, action, block_position: Vector3i { x, y, z }, face, ..Self::default() }
    }
}
