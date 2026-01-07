//! Minecraft protocol codec definition
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
//!
//! This module defines the protocol codec for Minecraft 1.21.4 (protocol version 774).
//! Packet IDs are determined by registration order, matching MCProtocolLib exactly.

use once_cell::sync::Lazy;

use crate::packets::clientbound::*;
use crate::protocol_codec::ProtocolCodec;
use crate::registry::MinecraftPacketRegistryBuilder;
use crate::state::ProtocolState;

/// Protocol version for Minecraft 1.21.4
pub const PROTOCOL_VERSION: i32 = 774;

/// Minecraft version string
pub const MINECRAFT_VERSION: &str = "1.21.4";

/// The global Minecraft codec for protocol version 774 (1.21.4)
///
/// Packet IDs are assigned by registration order, matching MCProtocolLib.
/// Use `skip_clientbound(n)` to maintain correct ID ordering for unimplemented packets.
pub static MINECRAFT_CODEC: Lazy<ProtocolCodec> = Lazy::new(|| {
    ProtocolCodec::builder()
        .protocol_version(PROTOCOL_VERSION)
        .minecraft_version(MINECRAFT_VERSION)
        // TODO: Add HANDSHAKE state
        // TODO: Add LOGIN state
        // TODO: Add STATUS state
        // TODO: Add CONFIGURATION state
        .state(
            ProtocolState::Game,
            game_state_registry(),
        )
        .build()
});

/// Build the GAME state packet registry
///
/// Packet registration order MUST match MinecraftCodec.java exactly.
/// Use skip_clientbound(n) for unimplemented packets to maintain correct IDs.
///
/// IDs based on MCProtocolLib protocol version 774 (1.21.4):
/// https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
fn game_state_registry() -> MinecraftPacketRegistryBuilder {
    MinecraftPacketRegistryBuilder::new()
        // === Clientbound packets ===
        // Registration order determines packet ID (starting at 0)
        //
        // ID 0: Skip (Delimiter)
        .skip_clientbound(1)
        // ID 1: AddEntity
        .register_clientbound::<ClientboundAddEntityPacket>()
        // ID 2: Animate
        .register_clientbound::<ClientboundAnimatePacket>()
        // IDs 3-9: Skip (AwardStats, BlockChangedAck, BlockDestruction,
        //          BlockEntityData, BlockEvent, BlockUpdate, BossEvent)
        .skip_clientbound(7)
        // ID 10: ChangeDifficulty
        .register_clientbound::<ClientboundChangeDifficultyPacket>()
        // ID 11: ChunkBatchFinished
        .register_clientbound::<ClientboundChunkBatchFinishedPacket>()
        // ID 12: ChunkBatchStart
        .register_clientbound::<ClientboundChunkBatchStartPacket>()
        // ID 13: Skip (ChunksBiomes)
        .skip_clientbound(1)
        // ID 14: ClearTitles
        .register_clientbound::<ClientboundClearTitlesPacket>()
        // IDs 15-24: Skip (CommandSuggestions, Commands, ContainerClose, ContainerSetContent,
        //             ContainerSetData, ContainerSetSlot, CookieRequest, Cooldown,
        //             CustomChatCompletions, CustomPayload)
        .skip_clientbound(10)
        // ID 25: DamageEvent
        .register_clientbound::<ClientboundDamageEventPacket>()
        // IDs 26-31: Skip (DebugBlockValue, DebugChunkValue, DebugEntityValue,
        //             DebugEvent, DebugSample, DeleteChat)
        .skip_clientbound(6)
        // ID 32: Disconnect
        .register_clientbound::<ClientboundDisconnectPacket>()
        // ID 33: DisguisedChat
        .register_clientbound::<ClientboundDisguisedChatPacket>()
        // ID 34: EntityEvent
        .register_clientbound::<ClientboundEntityEventPacket>()
        // IDs 35-36: Skip (EntityPositionSync, Explode)
        .skip_clientbound(2)
        // ID 37: ForgetLevelChunk
        .register_clientbound::<ClientboundForgetLevelChunkPacket>()
        // ID 38: GameEvent
        .register_clientbound::<ClientboundGameEventPacket>()
        // IDs 39-40: Skip (GameTestHighlightPos, MountScreenOpen)
        .skip_clientbound(2)
        // ID 41: HurtAnimation
        .register_clientbound::<ClientboundHurtAnimationPacket>()
        // ID 42: InitializeBorder
        .register_clientbound::<ClientboundInitializeBorderPacket>()
        // ID 43: KeepAlive
        .register_clientbound::<ClientboundKeepAlivePacket>()
        // ID 44: LevelChunkWithLight
        .register_clientbound::<ClientboundLevelChunkWithLightPacket>()
        // IDs 45-47: Skip (LevelEvent, LevelParticles, LightUpdate)
        .skip_clientbound(3)
        // ID 48: Login (Join Game)
        .register_clientbound::<ClientboundLoginPacket>()
        // IDs 49-50: Skip (MapItemData, MerchantOffers)
        .skip_clientbound(2)
        // ID 51: MoveEntityPos
        .register_clientbound::<ClientboundMoveEntityPosPacket>()
        // ID 52: MoveEntityPosRot
        .register_clientbound::<ClientboundMoveEntityPosRotPacket>()
        // ID 53: Skip (MoveMinecart)
        .skip_clientbound(1)
        // ID 54: MoveEntityRot
        .register_clientbound::<ClientboundMoveEntityRotPacket>()
        // IDs 55-58: Skip (MoveVehicle, OpenBook, OpenScreen, OpenSignEditor)
        .skip_clientbound(4)
        // ID 59: Ping
        .register_clientbound::<ClientboundPingPacket>()
        // IDs 60-61: Skip (PongResponse, PlaceGhostRecipe)
        .skip_clientbound(2)
        // ID 62: PlayerAbilities
        .register_clientbound::<ClientboundPlayerAbilitiesPacket>()
        // IDs 63-65: Skip (PlayerChat, PlayerCombatEnd, PlayerCombatEnter)
        .skip_clientbound(3)
        // ID 66: PlayerCombatKill
        .register_clientbound::<ClientboundPlayerCombatKillPacket>()
        // ID 67: PlayerInfoRemove
        .register_clientbound::<ClientboundPlayerInfoRemovePacket>()
        // ID 68: PlayerInfoUpdate
        .register_clientbound::<ClientboundPlayerInfoUpdatePacket>()
        // ID 69: PlayerLookAt
        .register_clientbound::<ClientboundPlayerLookAtPacket>()
        // ID 70: PlayerPosition
        .register_clientbound::<ClientboundPlayerPositionPacket>()
        // ID 71: PlayerRotation
        .register_clientbound::<ClientboundPlayerRotationPacket>()
        // IDs 72-74: Skip (RecipeBookAdd, RecipeBookRemove, RecipeBookSettings)
        .skip_clientbound(3)
        // ID 75: RemoveEntities
        .register_clientbound::<ClientboundRemoveEntitiesPacket>()
        // ID 76: RemoveMobEffect
        .register_clientbound::<ClientboundRemoveMobEffectPacket>()
        // IDs 77-79: Skip (ResetScore, ResourcePackPop, ResourcePackPush)
        .skip_clientbound(3)
        // ID 80: Respawn
        .register_clientbound::<ClientboundRespawnPacket>()
        // ID 81: RotateHead
        .register_clientbound::<ClientboundRotateHeadPacket>()
        // IDs 82-84: Skip (SectionBlocksUpdate, SelectAdvancementsTab, ServerData)
        .skip_clientbound(3)
        // ID 85: SetActionBarText
        .register_clientbound::<ClientboundSetActionBarTextPacket>()
        // ID 86: SetBorderCenter
        .register_clientbound::<ClientboundSetBorderCenterPacket>()
        // ID 87: SetBorderLerpSize
        .register_clientbound::<ClientboundSetBorderLerpSizePacket>()
        // ID 88: SetBorderSize
        .register_clientbound::<ClientboundSetBorderSizePacket>()
        // ID 89: SetBorderWarningDelay
        .register_clientbound::<ClientboundSetBorderWarningDelayPacket>()
        // ID 90: SetBorderWarningDistance
        .register_clientbound::<ClientboundSetBorderWarningDistancePacket>()
        // ID 91: Skip (SetCamera)
        .skip_clientbound(1)
        // ID 92: SetChunkCacheCenter
        .register_clientbound::<ClientboundSetChunkCacheCenterPacket>()
        // ID 93: SetChunkCacheRadius
        .register_clientbound::<ClientboundSetChunkCacheRadiusPacket>()
        // ID 94: Skip (SetCursorItem)
        .skip_clientbound(1)
        // ID 95: SetDefaultSpawnPosition
        .register_clientbound::<ClientboundSetDefaultSpawnPositionPacket>()
        // IDs 96-97: Skip (SetDisplayObjective, SetEntityData)
        .skip_clientbound(2)
        // ID 98: SetEntityLink
        .register_clientbound::<ClientboundSetEntityLinkPacket>()
        // ID 99: SetEntityMotion
        .register_clientbound::<ClientboundSetEntityMotionPacket>()
        // ID 100: Skip (SetEquipment)
        .skip_clientbound(1)
        // ID 101: SetExperience
        .register_clientbound::<ClientboundSetExperiencePacket>()
        // ID 102: SetHealth
        .register_clientbound::<ClientboundSetHealthPacket>()
        // ID 103: SetHeldSlot
        .register_clientbound::<ClientboundSetHeldSlotPacket>()
        // IDs 104-109: Skip (SetObjective, SetPassengers, SetPlayerInventory,
        //              SetPlayerTeam, SetScore, SetSimulationDistance)
        .skip_clientbound(6)
        // ID 110: SetSubtitleText
        .register_clientbound::<ClientboundSetSubtitleTextPacket>()
        // ID 111: SetTime
        .register_clientbound::<ClientboundSetTimePacket>()
        // ID 112: SetTitleText
        .register_clientbound::<ClientboundSetTitleTextPacket>()
        // ID 113: SetTitlesAnimation
        .register_clientbound::<ClientboundSetTitlesAnimationPacket>()
        // ID 114: Skip (SoundEntity)
        .skip_clientbound(1)
        // ID 115: Sound
        .register_clientbound::<ClientboundSoundPacket>()
        // ID 116: Skip (StartConfiguration)
        .skip_clientbound(1)
        // ID 117: StopSound
        .register_clientbound::<ClientboundStopSoundPacket>()
        // ID 118: Skip (StoreCookie)
        .skip_clientbound(1)
        // ID 119: SystemChat
        .register_clientbound::<ClientboundSystemChatPacket>()
        // IDs 120-122: Skip (TabList, TagQuery, TakeItemEntity)
        .skip_clientbound(3)
        // ID 123: TeleportEntity
        .register_clientbound::<ClientboundTeleportEntityPacket>()
        // ID 124: Skip (TestInstanceBlockStatus)
        .skip_clientbound(1)
        // ID 125: TickingState
        .register_clientbound::<ClientboundTickingStatePacket>()
        // ID 126: TickingStep
        .register_clientbound::<ClientboundTickingStepPacket>()
        // IDs 127-129: Skip (Transfer, UpdateAdvancements, UpdateAttributes)
        .skip_clientbound(3)
        // ID 130: UpdateMobEffect
        .register_clientbound::<ClientboundUpdateMobEffectPacket>()
        // ID 131: Skip (UpdateRecipes)
        .skip_clientbound(1)
        // ID 132: UpdateTags
        .register_clientbound::<ClientboundUpdateTagsPacket>()
        // IDs 133+: Skip remaining packets (ProjectilePower, CustomReportDetails, ServerLinks, etc.)
        .skip_clientbound(7)
        // === Serverbound packets ===
        // TODO: Add serverbound packet registrations
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_codec_version() {
        assert_eq!(MINECRAFT_CODEC.protocol_version(), 774);
        assert_eq!(MINECRAFT_CODEC.minecraft_version(), "1.21.4");
    }

    #[test]
    fn test_game_state_registry() {
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();

        // Verify packet IDs match MCProtocolLib order
        assert_eq!(
            registry.get_clientbound_id::<ClientboundAddEntityPacket>(),
            Some(1)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundAnimatePacket>(),
            Some(2)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundChangeDifficultyPacket>(),
            Some(10)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundChunkBatchFinishedPacket>(),
            Some(11)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundChunkBatchStartPacket>(),
            Some(12)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundClearTitlesPacket>(),
            Some(14)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundDamageEventPacket>(),
            Some(25)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundDisconnectPacket>(),
            Some(32)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundDisguisedChatPacket>(),
            Some(33)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundEntityEventPacket>(),
            Some(34)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundForgetLevelChunkPacket>(),
            Some(37)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundGameEventPacket>(),
            Some(38)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundHurtAnimationPacket>(),
            Some(41)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundInitializeBorderPacket>(),
            Some(42)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundKeepAlivePacket>(),
            Some(43)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundLoginPacket>(),
            Some(48)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMoveEntityPosPacket>(),
            Some(51)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMoveEntityPosRotPacket>(),
            Some(52)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMoveEntityRotPacket>(),
            Some(54)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPingPacket>(),
            Some(59)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerAbilitiesPacket>(),
            Some(62)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerCombatKillPacket>(),
            Some(66)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerInfoRemovePacket>(),
            Some(67)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerInfoUpdatePacket>(),
            Some(68)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerPositionPacket>(),
            Some(70)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerRotationPacket>(),
            Some(71)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundRemoveEntitiesPacket>(),
            Some(75)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundRemoveMobEffectPacket>(),
            Some(76)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundRespawnPacket>(),
            Some(80)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundRotateHeadPacket>(),
            Some(81)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetActionBarTextPacket>(),
            Some(85)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetBorderCenterPacket>(),
            Some(86)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetBorderLerpSizePacket>(),
            Some(87)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetBorderSizePacket>(),
            Some(88)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetBorderWarningDelayPacket>(),
            Some(89)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetBorderWarningDistancePacket>(),
            Some(90)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetChunkCacheCenterPacket>(),
            Some(92)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetChunkCacheRadiusPacket>(),
            Some(93)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetDefaultSpawnPositionPacket>(),
            Some(95)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetEntityMotionPacket>(),
            Some(99)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetExperiencePacket>(),
            Some(101)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetHealthPacket>(),
            Some(102)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetHeldSlotPacket>(),
            Some(103)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetSubtitleTextPacket>(),
            Some(110)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetTimePacket>(),
            Some(111)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetTitleTextPacket>(),
            Some(112)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetTitlesAnimationPacket>(),
            Some(113)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSystemChatPacket>(),
            Some(119)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundTickingStatePacket>(),
            Some(125)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundTickingStepPacket>(),
            Some(126)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundUpdateMobEffectPacket>(),
            Some(130)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundUpdateTagsPacket>(),
            Some(132)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSoundPacket>(),
            Some(115)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundStopSoundPacket>(),
            Some(117)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerLookAtPacket>(),
            Some(69)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetEntityLinkPacket>(),
            Some(98)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundTeleportEntityPacket>(),
            Some(123)
        );
    }
}
