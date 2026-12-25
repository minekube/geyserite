//! Minecraft protocol codec definition
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
//!
//! This module defines the protocol codec for Minecraft 26.2 (protocol version 776).
//! Packet IDs are determined by registration order, matching MCProtocolLib exactly.

use once_cell::sync::Lazy;

use crate::packets::clientbound::*;
use crate::packets::serverbound::*;
use crate::packets::login::*;
use crate::packets::debug::*;
use crate::packets::handshake::*;
use crate::packets::plain::*;
use crate::packets::status::*;
use crate::protocol_codec::ProtocolCodec;
use crate::registry::MinecraftPacketRegistryBuilder;
use crate::state::ProtocolState;

/// Protocol version for Minecraft 26.2
pub const PROTOCOL_VERSION: i32 = 776;

/// Minecraft version string
pub const MINECRAFT_VERSION: &str = "26.2";

/// The global Minecraft codec for protocol version 776 (26.2)
///
/// Packet IDs are assigned by registration order, matching MCProtocolLib.
pub static MINECRAFT_CODEC: Lazy<ProtocolCodec> = Lazy::new(|| {
    ProtocolCodec::builder()
        .protocol_version(PROTOCOL_VERSION)
        .minecraft_version(MINECRAFT_VERSION)
        .state(
            ProtocolState::Handshake,
            handshake_state_registry(),
        )
        .state(
            ProtocolState::Login,
            login_state_registry(),
        )
        .state(
            ProtocolState::Status,
            status_state_registry(),
        )
        .state(
            ProtocolState::Configuration,
            configuration_state_registry(),
        )
        .state(
            ProtocolState::Game,
            game_state_registry(),
        )
        .build()
});

/// Build the HANDSHAKE state packet registry
///
/// Handshake only has one serverbound packet: ClientIntentionPacket
fn handshake_state_registry() -> MinecraftPacketRegistryBuilder {
    MinecraftPacketRegistryBuilder::new()
        // === Serverbound packets ===
        // ID 0: ClientIntention (the handshake packet)
        .register_serverbound::<ClientIntentionPacket>()
        // No clientbound packets in handshake state
}

/// Build the STATUS state packet registry
fn status_state_registry() -> MinecraftPacketRegistryBuilder {
    MinecraftPacketRegistryBuilder::new()
        // === Clientbound packets ===
        // ID 0: StatusResponse
        .register_clientbound::<ClientboundStatusResponsePacket>()
        // ID 1: PongResponse
        .register_clientbound::<ClientboundPongResponsePacket>()
        // === Serverbound packets ===
        // ID 0: StatusRequest
        .register_serverbound::<ServerboundStatusRequestPacket>()
        // ID 1: PingRequest
        .register_serverbound::<ServerboundPingRequestPacket>()
}

/// Build the LOGIN state packet registry
///
/// Packet registration order MUST match MinecraftCodec.java exactly.
fn login_state_registry() -> MinecraftPacketRegistryBuilder {
    MinecraftPacketRegistryBuilder::new()
        // === Clientbound packets ===
        // ID 0: LoginDisconnect
        .register_clientbound::<ClientboundLoginDisconnectPacket>()
        // ID 1: Hello (encryption request)
        .register_clientbound::<ClientboundLoginHelloPacket>()
        // ID 2: LoginFinished (login success)
        .register_clientbound::<ClientboundLoginFinishedPacket>()
        // ID 3: LoginCompression
        .register_clientbound::<ClientboundLoginCompressionPacket>()
        // ID 4: CustomQuery
        .register_clientbound::<ClientboundCustomQueryPacket>()
        // ID 5: CookieRequest (reuse from Game state)
        .register_clientbound::<ClientboundCookieRequestPacket>()
        // === Serverbound packets ===
        // ID 0: Hello (login start)
        .register_serverbound::<ServerboundLoginHelloPacket>()
        // ID 1: Key (encryption response)
        .register_serverbound::<ServerboundKeyPacket>()
        // ID 2: CustomQueryAnswer
        .register_serverbound::<ServerboundCustomQueryAnswerPacket>()
        // ID 3: LoginAcknowledged
        .register_serverbound::<ServerboundLoginAcknowledgedPacket>()
        // ID 4: CookieResponse (reuse from Game state)
        .register_serverbound::<ServerboundCookieResponsePacket>()
}

/// Build the CONFIGURATION state packet registry
///
/// Packet registration order MUST match MinecraftCodec.java exactly.
fn configuration_state_registry() -> MinecraftPacketRegistryBuilder {
    MinecraftPacketRegistryBuilder::new()
        // === Clientbound packets ===
        // ID 0: CookieRequest
        .register_clientbound::<ClientboundCookieRequestPacket>()
        // ID 1: CustomPayload (reuse Game state packet)
        .register_clientbound::<ClientboundCustomPayloadPacket>()
        // ID 2: Disconnect (reuse Game state packet)
        .register_clientbound::<ClientboundDisconnectPacket>()
        // ID 3: FinishConfiguration
        .register_clientbound::<ClientboundFinishConfigurationPacket>()
        // ID 4: KeepAlive (reuse Game state packet)
        .register_clientbound::<ClientboundKeepAlivePacket>()
        // ID 5: Ping (reuse Game state packet)
        .register_clientbound::<ClientboundPingPacket>()
        // ID 6: ResetChat
        .register_clientbound::<ClientboundResetChatPacket>()
        // ID 7: RegistryData
        .register_clientbound::<ClientboundRegistryDataPacket>()
        // ID 8: ResourcePackPop
        .register_clientbound::<ClientboundResourcePackPopPacket>()
        // ID 9: ResourcePackPush (reuse Game state packet)
        .register_clientbound::<ClientboundResourcePackPushPacket>()
        // ID 10: StoreCookie
        .register_clientbound::<ClientboundStoreCookiePacket>()
        // ID 11: Transfer (reuse Game state packet)
        .register_clientbound::<ClientboundTransferPacket>()
        // ID 12: UpdateEnabledFeatures
        .register_clientbound::<ClientboundUpdateEnabledFeaturesPacket>()
        // ID 13: UpdateTags (reuse Game state packet)
        .register_clientbound::<ClientboundUpdateTagsPacket>()
        // ID 14: SelectKnownPacks
        .register_clientbound::<ClientboundSelectKnownPacksPacket>()
        // ID 15: CustomReportDetails
        .register_clientbound::<ClientboundCustomReportDetailsPacket>()
        // ID 16: ServerLinks
        .register_clientbound::<ClientboundServerLinksPacket>()
        // ID 17: ClearDialog (reuse Game state packet)
        .register_clientbound::<ClientboundClearDialogPacket>()
        // ID 18: ShowDialogConfiguration
        .register_clientbound::<ClientboundShowDialogConfigurationPacket>()
        // ID 19: CodeOfConduct
        .register_clientbound::<ClientboundCodeOfConductPacket>()
        // === Serverbound packets ===
        // ID 0: ClientInformation
        .register_serverbound::<ServerboundClientInformationPacket>()
        // ID 1: CookieResponse
        .register_serverbound::<ServerboundCookieResponsePacket>()
        // ID 2: CustomPayload
        .register_serverbound::<ServerboundCustomPayloadPacket>()
        // ID 3: FinishConfiguration
        .register_serverbound::<ServerboundFinishConfigurationPacket>()
        // ID 4: KeepAlive
        .register_serverbound::<ServerboundKeepAlivePacket>()
        // ID 5: Pong
        .register_serverbound::<ServerboundPongPacket>()
        // ID 6: ResourcePack
        .register_serverbound::<ServerboundResourcePackResponsePacket>()
        // ID 7: SelectKnownPacks
        .register_serverbound::<ServerboundSelectKnownPacksPacket>()
        // ID 8: CustomClickAction
        .register_serverbound::<ServerboundCustomClickActionPacket>()
        // ID 9: AcceptCodeOfConduct
        .register_serverbound::<ServerboundAcceptCodeOfConductPacket>()
}

/// Build the GAME state packet registry
///
/// Packet registration order MUST match MinecraftCodec.java exactly.
///
/// IDs based on MCProtocolLib protocol version 775 (26.1):
/// https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
///
/// Two new clientbound packets were inserted vs. protocol 774, shifting every subsequent ID:
/// `ClientboundGameRuleValuesPacket` (after GameEvent) and `ClientboundLowDiskSpaceWarningPacket`
/// (after Login).
fn game_state_registry() -> MinecraftPacketRegistryBuilder {
    MinecraftPacketRegistryBuilder::new()
        // === Clientbound packets ===
        // Registration order determines packet ID (starting at 0)
        //
        // ID 0: Delimiter
        .register_clientbound::<ClientboundDelimiterPacket>()
        // ID 1: AddEntity
        .register_clientbound::<ClientboundAddEntityPacket>()
        // ID 2: Animate
        .register_clientbound::<ClientboundAnimatePacket>()
        // ID 3: AwardStats
        .register_clientbound::<ClientboundAwardStatsPacket>()
        // ID 4: BlockChangedAck
        .register_clientbound::<ClientboundBlockChangedAckPacket>()
        // ID 5: BlockDestruction
        .register_clientbound::<ClientboundBlockDestructionPacket>()
        // ID 6: BlockEntityData
        .register_clientbound::<ClientboundBlockEntityDataPacket>()
        // ID 7: BlockEvent
        .register_clientbound::<ClientboundBlockEventPacket>()
        // ID 8: BlockUpdate
        .register_clientbound::<ClientboundBlockUpdatePacket>()
        // ID 9: BossEvent
        .register_clientbound::<ClientboundBossEventPacket>()
        // ID 10: ChangeDifficulty
        .register_clientbound::<ClientboundChangeDifficultyPacket>()
        // ID 11: ChunkBatchFinished
        .register_clientbound::<ClientboundChunkBatchFinishedPacket>()
        // ID 12: ChunkBatchStart
        .register_clientbound::<ClientboundChunkBatchStartPacket>()
        // ID 13: ChunksBiomes
        .register_clientbound::<ClientboundChunksBiomesPacket>()
        // ID 14: ClearTitles
        .register_clientbound::<ClientboundClearTitlesPacket>()
        // ID 15: CommandSuggestions
        .register_clientbound::<ClientboundCommandSuggestionsPacket>()
        // ID 16: Commands
        .register_clientbound::<ClientboundCommandsPacket>()
        // ID 17: ContainerClose
        .register_clientbound::<ClientboundContainerClosePacket>()
        // ID 18: ContainerSetContent
        .register_clientbound::<ClientboundContainerSetContentPacket>()
        // ID 19: ContainerSetData
        .register_clientbound::<ClientboundContainerSetDataPacket>()
        // ID 20: ContainerSetSlot
        .register_clientbound::<ClientboundContainerSetSlotPacket>()
        // ID 21: CookieRequest
        .register_clientbound::<ClientboundCookieRequestPacket>()
        // ID 22: Cooldown
        .register_clientbound::<ClientboundCooldownPacket>()
        // ID 23: CustomChatCompletions
        .register_clientbound::<ClientboundCustomChatCompletionsPacket>()
        // ID 24: CustomPayload
        .register_clientbound::<ClientboundCustomPayloadPacket>()
        // ID 25: DamageEvent
        .register_clientbound::<ClientboundDamageEventPacket>()
        // ID 26: DebugBlockValue
        .register_clientbound::<ClientboundDebugBlockValuePacket>()
        // ID 27: DebugChunkValue
        .register_clientbound::<ClientboundDebugChunkValuePacket>()
        // ID 28: DebugEntityValue
        .register_clientbound::<ClientboundDebugEntityValuePacket>()
        // ID 29: DebugEvent
        .register_clientbound::<ClientboundDebugEventPacket>()
        // ID 30: DebugSample
        .register_clientbound::<ClientboundDebugSamplePacket>()
        // ID 31: DeleteChat
        .register_clientbound::<ClientboundDeleteChatPacket>()
        // ID 32: Disconnect
        .register_clientbound::<ClientboundDisconnectPacket>()
        // ID 33: DisguisedChat
        .register_clientbound::<ClientboundDisguisedChatPacket>()
        // ID 34: EntityEvent
        .register_clientbound::<ClientboundEntityEventPacket>()
        // ID 35: EntityPositionSync
        .register_clientbound::<ClientboundEntityPositionSyncPacket>()
        // ID 36: Explode
        .register_clientbound::<ClientboundExplodePacket>()
        // ID 37: ForgetLevelChunk
        .register_clientbound::<ClientboundForgetLevelChunkPacket>()
        // ID 38: GameEvent
        .register_clientbound::<ClientboundGameEventPacket>()
        // ID 39: GameRuleValues (NEW in 775)
        .register_clientbound::<ClientboundGameRuleValuesPacket>()
        // ID 40: GameTestHighlightPos
        .register_clientbound::<ClientboundGameTestHighlightPosPacket>()
        // ID 41: MountScreenOpen
        .register_clientbound::<ClientboundMountScreenOpenPacket>()
        // ID 42: HurtAnimation
        .register_clientbound::<ClientboundHurtAnimationPacket>()
        // ID 43: InitializeBorder
        .register_clientbound::<ClientboundInitializeBorderPacket>()
        // ID 44: KeepAlive
        .register_clientbound::<ClientboundKeepAlivePacket>()
        // ID 45: LevelChunkWithLight
        .register_clientbound::<ClientboundLevelChunkWithLightPacket>()
        // ID 46: LevelEvent
        .register_clientbound::<ClientboundLevelEventPacket>()
        // ID 47: LevelParticles
        .register_clientbound::<ClientboundLevelParticlesPacket>()
        // ID 48: LightUpdate
        .register_clientbound::<ClientboundLightUpdatePacket>()
        // ID 49: Login (Join Game)
        .register_clientbound::<ClientboundLoginPacket>()
        // ID 50: LowDiskSpaceWarning (NEW in 775)
        .register_clientbound::<ClientboundLowDiskSpaceWarningPacket>()
        // ID 51: MapItemData
        .register_clientbound::<ClientboundMapItemDataPacket>()
        // ID 52: MerchantOffers
        .register_clientbound::<ClientboundMerchantOffersPacket>()
        // ID 53: MoveEntityPos
        .register_clientbound::<ClientboundMoveEntityPosPacket>()
        // ID 54: MoveEntityPosRot
        .register_clientbound::<ClientboundMoveEntityPosRotPacket>()
        // ID 55: MoveMinecart
        .register_clientbound::<ClientboundMoveMinecartPacket>()
        // ID 56: MoveEntityRot
        .register_clientbound::<ClientboundMoveEntityRotPacket>()
        // ID 57: MoveVehicle
        .register_clientbound::<ClientboundMoveVehiclePacket>()
        // ID 58: OpenBook
        .register_clientbound::<ClientboundOpenBookPacket>()
        // ID 59: OpenScreen
        .register_clientbound::<ClientboundOpenScreenPacket>()
        // ID 60: OpenSignEditor
        .register_clientbound::<ClientboundOpenSignEditorPacket>()
        // ID 61: Ping
        .register_clientbound::<ClientboundPingPacket>()
        // ID 62: PongResponse
        .register_clientbound::<ClientboundPongResponsePacket>()
        // ID 63: PlaceGhostRecipe
        .register_clientbound::<ClientboundPlaceGhostRecipePacket>()
        // ID 64: PlayerAbilities
        .register_clientbound::<ClientboundPlayerAbilitiesPacket>()
        // ID 65: PlayerChat
        .register_clientbound::<ClientboundPlayerChatPacket>()
        // ID 66: PlayerCombatEnd
        .register_clientbound::<ClientboundPlayerCombatEndPacket>()
        // ID 67: PlayerCombatEnter
        .register_clientbound::<ClientboundPlayerCombatEnterPacket>()
        // ID 68: PlayerCombatKill
        .register_clientbound::<ClientboundPlayerCombatKillPacket>()
        // ID 69: PlayerInfoRemove
        .register_clientbound::<ClientboundPlayerInfoRemovePacket>()
        // ID 70: PlayerInfoUpdate
        .register_clientbound::<ClientboundPlayerInfoUpdatePacket>()
        // ID 71: PlayerLookAt
        .register_clientbound::<ClientboundPlayerLookAtPacket>()
        // ID 72: PlayerPosition
        .register_clientbound::<ClientboundPlayerPositionPacket>()
        // ID 73: PlayerRotation
        .register_clientbound::<ClientboundPlayerRotationPacket>()
        // ID 74: RecipeBookAdd
        .register_clientbound::<ClientboundRecipeBookAddPacket>()
        // ID 75: RecipeBookRemove
        .register_clientbound::<ClientboundRecipeBookRemovePacket>()
        // ID 76: RecipeBookSettings
        .register_clientbound::<ClientboundRecipeBookSettingsPacket>()
        // ID 77: RemoveEntities
        .register_clientbound::<ClientboundRemoveEntitiesPacket>()
        // ID 78: RemoveMobEffect
        .register_clientbound::<ClientboundRemoveMobEffectPacket>()
        // ID 79: ResetScore
        .register_clientbound::<ClientboundResetScorePacket>()
        // ID 80: ResourcePackPop
        .register_clientbound::<ClientboundResourcePackPopPacket>()
        // ID 81: ResourcePackPush
        .register_clientbound::<ClientboundResourcePackPushPacket>()
        // ID 82: Respawn
        .register_clientbound::<ClientboundRespawnPacket>()
        // ID 83: RotateHead
        .register_clientbound::<ClientboundRotateHeadPacket>()
        // ID 84: SectionBlocksUpdate
        .register_clientbound::<ClientboundSectionBlocksUpdatePacket>()
        // ID 85: SelectAdvancementsTab
        .register_clientbound::<ClientboundSelectAdvancementsTabPacket>()
        // ID 86: ServerData
        .register_clientbound::<ClientboundServerDataPacket>()
        // ID 87: SetActionBarText
        .register_clientbound::<ClientboundSetActionBarTextPacket>()
        // ID 88: SetBorderCenter
        .register_clientbound::<ClientboundSetBorderCenterPacket>()
        // ID 89: SetBorderLerpSize
        .register_clientbound::<ClientboundSetBorderLerpSizePacket>()
        // ID 90: SetBorderSize
        .register_clientbound::<ClientboundSetBorderSizePacket>()
        // ID 91: SetBorderWarningDelay
        .register_clientbound::<ClientboundSetBorderWarningDelayPacket>()
        // ID 92: SetBorderWarningDistance
        .register_clientbound::<ClientboundSetBorderWarningDistancePacket>()
        // ID 93: SetCamera
        .register_clientbound::<ClientboundSetCameraPacket>()
        // ID 94: SetChunkCacheCenter
        .register_clientbound::<ClientboundSetChunkCacheCenterPacket>()
        // ID 95: SetChunkCacheRadius
        .register_clientbound::<ClientboundSetChunkCacheRadiusPacket>()
        // ID 96: SetCursorItem
        .register_clientbound::<ClientboundSetCursorItemPacket>()
        // ID 97: SetDefaultSpawnPosition
        .register_clientbound::<ClientboundSetDefaultSpawnPositionPacket>()
        // ID 98: SetDisplayObjective
        .register_clientbound::<ClientboundSetDisplayObjectivePacket>()
        // ID 99: SetEntityData
        .register_clientbound::<ClientboundSetEntityDataPacket>()
        // ID 100: SetEntityLink
        .register_clientbound::<ClientboundSetEntityLinkPacket>()
        // ID 101: SetEntityMotion
        .register_clientbound::<ClientboundSetEntityMotionPacket>()
        // ID 102: SetEquipment
        .register_clientbound::<ClientboundSetEquipmentPacket>()
        // ID 103: SetExperience
        .register_clientbound::<ClientboundSetExperiencePacket>()
        // ID 104: SetHealth
        .register_clientbound::<ClientboundSetHealthPacket>()
        // ID 105: SetHeldSlot
        .register_clientbound::<ClientboundSetHeldSlotPacket>()
        // ID 106: SetObjective
        .register_clientbound::<ClientboundSetObjectivePacket>()
        // ID 107: SetPassengers
        .register_clientbound::<ClientboundSetPassengersPacket>()
        // ID 108: SetPlayerInventory
        .register_clientbound::<ClientboundSetPlayerInventoryPacket>()
        // ID 109: SetPlayerTeam
        .register_clientbound::<ClientboundSetPlayerTeamPacket>()
        // ID 110: SetScore
        .register_clientbound::<ClientboundSetScorePacket>()
        // ID 111: SetSimulationDistance
        .register_clientbound::<ClientboundSetSimulationDistancePacket>()
        // ID 112: SetSubtitleText
        .register_clientbound::<ClientboundSetSubtitleTextPacket>()
        // ID 113: SetTime
        .register_clientbound::<ClientboundSetTimePacket>()
        // ID 114: SetTitleText
        .register_clientbound::<ClientboundSetTitleTextPacket>()
        // ID 115: SetTitlesAnimation
        .register_clientbound::<ClientboundSetTitlesAnimationPacket>()
        // ID 116: SoundEntity
        .register_clientbound::<ClientboundSoundEntityPacket>()
        // ID 117: Sound
        .register_clientbound::<ClientboundSoundPacket>()
        // ID 118: StartConfiguration
        .register_clientbound::<ClientboundStartConfigurationPacket>()
        // ID 119: StopSound
        .register_clientbound::<ClientboundStopSoundPacket>()
        // ID 120: StoreCookie
        .register_clientbound::<ClientboundStoreCookiePacket>()
        // ID 121: SystemChat
        .register_clientbound::<ClientboundSystemChatPacket>()
        // ID 122: TabList
        .register_clientbound::<ClientboundTabListPacket>()
        // ID 123: TagQuery
        .register_clientbound::<ClientboundTagQueryPacket>()
        // ID 124: TakeItemEntity
        .register_clientbound::<ClientboundTakeItemEntityPacket>()
        // ID 125: TeleportEntity
        .register_clientbound::<ClientboundTeleportEntityPacket>()
        // ID 126: TestInstanceBlockStatus
        .register_clientbound::<ClientboundTestInstanceBlockStatus>()
        // ID 127: TickingState
        .register_clientbound::<ClientboundTickingStatePacket>()
        // ID 128: TickingStep
        .register_clientbound::<ClientboundTickingStepPacket>()
        // ID 129: Transfer
        .register_clientbound::<ClientboundTransferPacket>()
        // ID 130: UpdateAdvancements
        .register_clientbound::<ClientboundUpdateAdvancementsPacket>()
        // ID 131: UpdateAttributes
        .register_clientbound::<ClientboundUpdateAttributesPacket>()
        // ID 132: UpdateMobEffect
        .register_clientbound::<ClientboundUpdateMobEffectPacket>()
        // ID 133: UpdateRecipes
        .register_clientbound::<ClientboundUpdateRecipesPacket>()
        // ID 134: UpdateTags
        .register_clientbound::<ClientboundUpdateTagsPacket>()
        // ID 135: ProjectilePower
        .register_clientbound::<ClientboundProjectilePowerPacket>()
        // ID 136: CustomReportDetails
        .register_clientbound::<ClientboundCustomReportDetailsPacket>()
        // ID 137: ServerLinks
        .register_clientbound::<ClientboundServerLinksPacket>()
        // ID 138: TrackedWaypoint
        .register_clientbound::<ClientboundTrackedWaypointPacket>()
        // ID 139: ClearDialog
        .register_clientbound::<ClientboundClearDialogPacket>()
        // ID 140: ShowDialogGame
        .register_clientbound::<ClientboundShowDialogGamePacket>()
        // === Serverbound packets ===
        // IDs based on MCProtocolLib for protocol 775 (26.1).
        //
        // Two new serverbound packets were inserted vs. protocol 774, shifting every subsequent
        // ID: `ServerboundAttackPacket` (after AcceptTeleportation - split out of Interact) and
        // `ServerboundSetGameRulePacket` (after SetCreativeModeSlot). `ServerboundSpectateEntityPacket`
        // (renamed to `ServerboundSpectatorActionPacket` in 776/26.2, entityId became
        // OPTIONAL_VAR_INT) was also newly added (after SignUpdate).
        //
        // ID 0: AcceptTeleportation
        .register_serverbound::<ServerboundAcceptTeleportationPacket>()
        // ID 1: Attack (NEW in 775 - split out of Interact's old ATTACK action)
        .register_serverbound::<ServerboundAttackPacket>()
        // ID 2: BlockEntityTagQuery
        .register_serverbound::<ServerboundBlockEntityTagQueryPacket>()
        // ID 3: SelectBundleItem
        .register_serverbound::<ServerboundSelectBundleItemPacket>()
        // ID 4: ChangeDifficulty
        .register_serverbound::<ServerboundChangeDifficultyPacket>()
        // ID 5: ChangeGameMode
        .register_serverbound::<ServerboundChangeGameModePacket>()
        // ID 6: ChatAck
        .register_serverbound::<ServerboundChatAckPacket>()
        // ID 7: ChatCommand
        .register_serverbound::<ServerboundChatCommandPacket>()
        // ID 8: ChatCommandSigned
        .register_serverbound::<ServerboundChatCommandSignedPacket>()
        // ID 9: Chat
        .register_serverbound::<ServerboundChatPacket>()
        // ID 10: ChatSessionUpdate
        .register_serverbound::<ServerboundChatSessionUpdatePacket>()
        // ID 11: ChunkBatchReceived
        .register_serverbound::<ServerboundChunkBatchReceivedPacket>()
        // ID 12: ClientCommand
        .register_serverbound::<ServerboundClientCommandPacket>()
        // ID 13: ClientTickEnd
        .register_serverbound::<ServerboundClientTickEndPacket>()
        // ID 14: ClientInformation
        .register_serverbound::<ServerboundClientInformationPacket>()
        // ID 15: CommandSuggestion
        .register_serverbound::<ServerboundCommandSuggestionPacket>()
        // ID 16: ConfigurationAcknowledged
        .register_serverbound::<ServerboundConfigurationAcknowledgedPacket>()
        // ID 17: ContainerButtonClick
        .register_serverbound::<ServerboundContainerButtonClickPacket>()
        // ID 18: ContainerClick
        .register_serverbound::<ServerboundContainerClickPacket>()
        // ID 19: ContainerClose
        .register_serverbound::<ServerboundContainerClosePacket>()
        // ID 20: ContainerSlotStateChanged
        .register_serverbound::<ServerboundContainerSlotStateChangedPacket>()
        // ID 21: CookieResponse
        .register_serverbound::<ServerboundCookieResponsePacket>()
        // ID 22: CustomPayload
        .register_serverbound::<ServerboundCustomPayloadPacket>()
        // ID 23: DebugSubscriptionRequest
        .register_serverbound::<ServerboundDebugSubscriptionRequestPacket>()
        // ID 24: EditBook
        .register_serverbound::<ServerboundEditBookPacket>()
        // ID 25: EntityTagQuery
        .register_serverbound::<ServerboundEntityTagQuery>()
        // ID 26: Interact
        .register_serverbound::<ServerboundInteractPacket>()
        // ID 27: JigsawGenerate
        .register_serverbound::<ServerboundJigsawGeneratePacket>()
        // ID 28: KeepAlive
        .register_serverbound::<ServerboundKeepAlivePacket>()
        // ID 29: LockDifficulty
        .register_serverbound::<ServerboundLockDifficultyPacket>()
        // ID 30: MovePlayerPos
        .register_serverbound::<ServerboundMovePlayerPosPacket>()
        // ID 31: MovePlayerPosRot
        .register_serverbound::<ServerboundMovePlayerPosRotPacket>()
        // ID 32: MovePlayerRot
        .register_serverbound::<ServerboundMovePlayerRotPacket>()
        // ID 33: MovePlayerStatusOnly
        .register_serverbound::<ServerboundMovePlayerStatusOnlyPacket>()
        // ID 34: MoveVehicle
        .register_serverbound::<ServerboundMoveVehiclePacket>()
        // ID 35: PaddleBoat
        .register_serverbound::<ServerboundPaddleBoatPacket>()
        // ID 36: PickItemFromBlock
        .register_serverbound::<ServerboundPickItemFromBlockPacket>()
        // ID 37: PickItemFromEntity
        .register_serverbound::<ServerboundPickItemFromEntityPacket>()
        // ID 38: PingRequest
        .register_serverbound::<ServerboundPingRequestPacket>()
        // ID 39: PlaceRecipe
        .register_serverbound::<ServerboundPlaceRecipePacket>()
        // ID 40: PlayerAbilities
        .register_serverbound::<ServerboundPlayerAbilitiesPacket>()
        // ID 41: PlayerAction
        .register_serverbound::<ServerboundPlayerActionPacket>()
        // ID 42: PlayerCommand
        .register_serverbound::<ServerboundPlayerCommandPacket>()
        // ID 43: PlayerInput
        .register_serverbound::<ServerboundPlayerInputPacket>()
        // ID 44: PlayerLoaded
        .register_serverbound::<ServerboundPlayerLoadedPacket>()
        // ID 45: Pong
        .register_serverbound::<ServerboundPongPacket>()
        // ID 46: RecipeBookChangeSettings
        .register_serverbound::<ServerboundRecipeBookChangeSettingsPacket>()
        // ID 47: RecipeBookSeenRecipe
        .register_serverbound::<ServerboundRecipeBookSeenRecipePacket>()
        // ID 48: RenameItem
        .register_serverbound::<ServerboundRenameItemPacket>()
        // ID 49: ResourcePack
        .register_serverbound::<ServerboundResourcePackResponsePacket>()
        // ID 50: SeenAdvancements
        .register_serverbound::<ServerboundSeenAdvancementsPacket>()
        // ID 51: SelectTrade
        .register_serverbound::<ServerboundSelectTradePacket>()
        // ID 52: SetBeacon
        .register_serverbound::<ServerboundSetBeaconPacket>()
        // ID 53: SetCarriedItem
        .register_serverbound::<ServerboundSetCarriedItemPacket>()
        // ID 54: SetCommandBlock
        .register_serverbound::<ServerboundSetCommandBlockPacket>()
        // ID 55: SetCommandMinecart
        .register_serverbound::<ServerboundSetCommandMinecartPacket>()
        // ID 56: SetCreativeModeSlot
        .register_serverbound::<ServerboundSetCreativeModeSlotPacket>()
        // ID 57: SetGameRule (NEW in 775)
        .register_serverbound::<ServerboundSetGameRulePacket>()
        // ID 58: SetJigsawBlock
        .register_serverbound::<ServerboundSetJigsawBlockPacket>()
        // ID 59: SetStructureBlock
        .register_serverbound::<ServerboundSetStructureBlockPacket>()
        // ID 60: SetTestBlock
        .register_serverbound::<ServerboundSetTestBlockPacket>()
        // ID 61: SignUpdate
        .register_serverbound::<ServerboundSignUpdatePacket>()
        // ID 62: SpectatorAction (NEW in 775 as SpectateEntity; renamed + entityId became
        // OPTIONAL_VAR_INT in 776/26.2 - see ServerboundSpectatorActionPacket)
        .register_serverbound::<ServerboundSpectatorActionPacket>()
        // ID 63: Swing
        .register_serverbound::<ServerboundSwingPacket>()
        // ID 64: TeleportToEntity
        .register_serverbound::<ServerboundTeleportToEntityPacket>()
        // ID 65: TestInstanceBlockAction
        .register_serverbound::<ServerboundTestInstanceBlockActionPacket>()
        // ID 66: UseItemOn
        .register_serverbound::<ServerboundUseItemOnPacket>()
        // ID 67: UseItem
        .register_serverbound::<ServerboundUseItemPacket>()
        // ID 68: CustomClickAction
        .register_serverbound::<ServerboundCustomClickActionPacket>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_codec_version() {
        assert_eq!(MINECRAFT_CODEC.protocol_version(), 776);
        assert_eq!(MINECRAFT_CODEC.minecraft_version(), "26.2");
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
            registry.get_serverbound_id::<ServerboundChatCommandPacket>(),
            Some(7)
        );
        assert_eq!(
            registry.get_serverbound_id::<ServerboundChatCommandSignedPacket>(),
            Some(8)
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
            registry.get_clientbound_id::<ClientboundCustomPayloadPacket>(),
            Some(24)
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
            registry.get_clientbound_id::<ClientboundExplodePacket>(),
            Some(36)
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
            Some(42)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundInitializeBorderPacket>(),
            Some(43)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundKeepAlivePacket>(),
            Some(44)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundLevelParticlesPacket>(),
            Some(47)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundLoginPacket>(),
            Some(49)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMapItemDataPacket>(),
            Some(51)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMoveEntityPosPacket>(),
            Some(53)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMoveEntityPosRotPacket>(),
            Some(54)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMoveMinecartPacket>(),
            Some(55)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMoveEntityRotPacket>(),
            Some(56)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPingPacket>(),
            Some(61)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerAbilitiesPacket>(),
            Some(64)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerCombatKillPacket>(),
            Some(68)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerInfoRemovePacket>(),
            Some(69)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerInfoUpdatePacket>(),
            Some(70)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerPositionPacket>(),
            Some(72)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerRotationPacket>(),
            Some(73)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundRemoveEntitiesPacket>(),
            Some(77)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundRemoveMobEffectPacket>(),
            Some(78)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundRespawnPacket>(),
            Some(82)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundRotateHeadPacket>(),
            Some(83)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetActionBarTextPacket>(),
            Some(87)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetBorderCenterPacket>(),
            Some(88)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetBorderLerpSizePacket>(),
            Some(89)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetBorderSizePacket>(),
            Some(90)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetBorderWarningDelayPacket>(),
            Some(91)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetBorderWarningDistancePacket>(),
            Some(92)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetCameraPacket>(),
            Some(93)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetChunkCacheCenterPacket>(),
            Some(94)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetChunkCacheRadiusPacket>(),
            Some(95)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetDefaultSpawnPositionPacket>(),
            Some(97)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetEntityMotionPacket>(),
            Some(101)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetExperiencePacket>(),
            Some(103)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetHealthPacket>(),
            Some(104)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetHeldSlotPacket>(),
            Some(105)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetSubtitleTextPacket>(),
            Some(112)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetTimePacket>(),
            Some(113)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetTitleTextPacket>(),
            Some(114)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetTitlesAnimationPacket>(),
            Some(115)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSystemChatPacket>(),
            Some(121)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundTickingStatePacket>(),
            Some(127)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundTickingStepPacket>(),
            Some(128)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundTransferPacket>(),
            Some(129)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundUpdateMobEffectPacket>(),
            Some(132)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundUpdateTagsPacket>(),
            Some(134)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSoundEntityPacket>(),
            Some(116)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSoundPacket>(),
            Some(117)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundStopSoundPacket>(),
            Some(119)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundPlayerLookAtPacket>(),
            Some(71)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetEntityLinkPacket>(),
            Some(100)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundTeleportEntityPacket>(),
            Some(125)
        );
        // Block entity data packet
        assert_eq!(
            registry.get_clientbound_id::<ClientboundBlockEntityDataPacket>(),
            Some(6)
        );
        // Block event packet
        assert_eq!(
            registry.get_clientbound_id::<ClientboundBlockEventPacket>(),
            Some(7)
        );
        // Container/inventory packets
        assert_eq!(
            registry.get_clientbound_id::<ClientboundContainerClosePacket>(),
            Some(17)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundContainerSetContentPacket>(),
            Some(18)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundContainerSetSlotPacket>(),
            Some(20)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundOpenScreenPacket>(),
            Some(59)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundOpenSignEditorPacket>(),
            Some(60)
        );
        // Vehicle packet
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMoveVehiclePacket>(),
            Some(57)
        );
        // Scoreboard packets
        assert_eq!(
            registry.get_clientbound_id::<ClientboundResetScorePacket>(),
            Some(79)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetDisplayObjectivePacket>(),
            Some(98)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetObjectivePacket>(),
            Some(106)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetPlayerTeamPacket>(),
            Some(109)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetScorePacket>(),
            Some(110)
        );
        // Resource pack packet
        assert_eq!(
            registry.get_clientbound_id::<ClientboundResourcePackPushPacket>(),
            Some(81)
        );
        // Advancements packet
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSelectAdvancementsTabPacket>(),
            Some(85)
        );
        // Block changed ack packet
        assert_eq!(
            registry.get_clientbound_id::<ClientboundBlockChangedAckPacket>(),
            Some(4)
        );
        // Award stats packet
        assert_eq!(
            registry.get_clientbound_id::<ClientboundAwardStatsPacket>(),
            Some(3)
        );
    }
}
