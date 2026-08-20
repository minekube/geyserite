//! Minecraft protocol codec definition
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
//!
//! This module defines the protocol codec for Minecraft 1.21.4 (protocol version 774).
//! Packet IDs are determined by registration order, matching MCProtocolLib exactly.

use once_cell::sync::Lazy;

use crate::packets::clientbound::*;
use crate::packets::serverbound::*;
use crate::packets::login::*;
use crate::packets::handshake::*;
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
        .state(
            ProtocolState::Handshake,
            handshake_state_registry(),
        )
        .state(
            ProtocolState::Login,
            login_state_registry(),
        )
        // STATUS state omitted - used for server list ping, not needed for gameplay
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
        // ID 6: Skip (ResetChat)
        .skip_clientbound(1)
        // ID 7: RegistryData
        .register_clientbound::<ClientboundRegistryDataPacket>()
        // ID 8: Skip (ResourcePackPop)
        .skip_clientbound(1)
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
        // ID 15: Skip (CustomReportDetails)
        .skip_clientbound(1)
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
        // ID 13: Skip (ChunksBiomes)
        .skip_clientbound(1)
        // ID 14: ClearTitles
        .register_clientbound::<ClientboundClearTitlesPacket>()
        // ID 15: Skip (CommandSuggestions)
        .skip_clientbound(1)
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
        // ID 21: Skip (CookieRequest)
        .skip_clientbound(1)
        // ID 22: Cooldown
        .register_clientbound::<ClientboundCooldownPacket>()
        // ID 23: Skip (CustomChatCompletions)
        .skip_clientbound(1)
        // ID 24: CustomPayload
        .register_clientbound::<ClientboundCustomPayloadPacket>()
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
        // ID 35: EntityPositionSync
        .register_clientbound::<ClientboundEntityPositionSyncPacket>()
        // ID 36: Explode
        .register_clientbound::<ClientboundExplodePacket>()
        // ID 37: ForgetLevelChunk
        .register_clientbound::<ClientboundForgetLevelChunkPacket>()
        // ID 38: GameEvent
        .register_clientbound::<ClientboundGameEventPacket>()
        // ID 39: Skip (GameTestHighlightPos)
        .skip_clientbound(1)
        // ID 40: MountScreenOpen
        .register_clientbound::<ClientboundMountScreenOpenPacket>()
        // ID 41: HurtAnimation
        .register_clientbound::<ClientboundHurtAnimationPacket>()
        // ID 42: InitializeBorder
        .register_clientbound::<ClientboundInitializeBorderPacket>()
        // ID 43: KeepAlive
        .register_clientbound::<ClientboundKeepAlivePacket>()
        // ID 44: LevelChunkWithLight
        .register_clientbound::<ClientboundLevelChunkWithLightPacket>()
        // ID 45: LevelEvent
        .register_clientbound::<ClientboundLevelEventPacket>()
        // ID 46: LevelParticles
        .register_clientbound::<ClientboundLevelParticlesPacket>()
        // ID 47: Skip (LightUpdate)
        .skip_clientbound(1)
        // ID 48: Login (Join Game)
        .register_clientbound::<ClientboundLoginPacket>()
        // ID 49: MapItemData
        .register_clientbound::<ClientboundMapItemDataPacket>()
        // ID 50: MerchantOffers
        .register_clientbound::<ClientboundMerchantOffersPacket>()
        // ID 51: MoveEntityPos
        .register_clientbound::<ClientboundMoveEntityPosPacket>()
        // ID 52: MoveEntityPosRot
        .register_clientbound::<ClientboundMoveEntityPosRotPacket>()
        // ID 53: MoveMinecart
        .register_clientbound::<ClientboundMoveMinecartPacket>()
        // ID 54: MoveEntityRot
        .register_clientbound::<ClientboundMoveEntityRotPacket>()
        // ID 55: MoveVehicle
        .register_clientbound::<ClientboundMoveVehiclePacket>()
        // ID 56: OpenBook
        .register_clientbound::<ClientboundOpenBookPacket>()
        // ID 57: OpenScreen
        .register_clientbound::<ClientboundOpenScreenPacket>()
        // ID 58: OpenSignEditor
        .register_clientbound::<ClientboundOpenSignEditorPacket>()
        // ID 59: Ping
        .register_clientbound::<ClientboundPingPacket>()
        // IDs 60-61: Skip (PongResponse, PlaceGhostRecipe)
        .skip_clientbound(2)
        // ID 62: PlayerAbilities
        .register_clientbound::<ClientboundPlayerAbilitiesPacket>()
        // ID 63: PlayerChat
        .register_clientbound::<ClientboundPlayerChatPacket>()
        // IDs 64-65: Skip (PlayerCombatEnd, PlayerCombatEnter)
        .skip_clientbound(2)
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
        // ID 72: RecipeBookAdd
        .register_clientbound::<ClientboundRecipeBookAddPacket>()
        // ID 73: RecipeBookRemove
        .register_clientbound::<ClientboundRecipeBookRemovePacket>()
        // ID 74: Skip (RecipeBookSettings)
        .skip_clientbound(1)
        // ID 75: RemoveEntities
        .register_clientbound::<ClientboundRemoveEntitiesPacket>()
        // ID 76: RemoveMobEffect
        .register_clientbound::<ClientboundRemoveMobEffectPacket>()
        // ID 77: ResetScore
        .register_clientbound::<ClientboundResetScorePacket>()
        // ID 78: Skip (ResourcePackPop)
        .skip_clientbound(1)
        // ID 79: ResourcePackPush
        .register_clientbound::<ClientboundResourcePackPushPacket>()
        // ID 80: Respawn
        .register_clientbound::<ClientboundRespawnPacket>()
        // ID 81: RotateHead
        .register_clientbound::<ClientboundRotateHeadPacket>()
        // ID 82: SectionBlocksUpdate
        .register_clientbound::<ClientboundSectionBlocksUpdatePacket>()
        // ID 83: SelectAdvancementsTab
        .register_clientbound::<ClientboundSelectAdvancementsTabPacket>()
        // ID 84: Skip (ServerData)
        .skip_clientbound(1)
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
        // ID 94: SetCursorItem
        .register_clientbound::<ClientboundSetCursorItemPacket>()
        // ID 95: SetDefaultSpawnPosition
        .register_clientbound::<ClientboundSetDefaultSpawnPositionPacket>()
        // ID 96: SetDisplayObjective
        .register_clientbound::<ClientboundSetDisplayObjectivePacket>()
        // ID 97: SetEntityData
        .register_clientbound::<ClientboundSetEntityDataPacket>()
        // ID 98: SetEntityLink
        .register_clientbound::<ClientboundSetEntityLinkPacket>()
        // ID 99: SetEntityMotion
        .register_clientbound::<ClientboundSetEntityMotionPacket>()
        // ID 100: SetEquipment
        .register_clientbound::<ClientboundSetEquipmentPacket>()
        // ID 101: SetExperience
        .register_clientbound::<ClientboundSetExperiencePacket>()
        // ID 102: SetHealth
        .register_clientbound::<ClientboundSetHealthPacket>()
        // ID 103: SetHeldSlot
        .register_clientbound::<ClientboundSetHeldSlotPacket>()
        // ID 104: SetObjective
        .register_clientbound::<ClientboundSetObjectivePacket>()
        // ID 105: SetPassengers
        .register_clientbound::<ClientboundSetPassengersPacket>()
        // ID 106: SetPlayerInventory
        .register_clientbound::<ClientboundSetPlayerInventoryPacket>()
        // ID 107: SetPlayerTeam
        .register_clientbound::<ClientboundSetPlayerTeamPacket>()
        // ID 108: SetScore
        .register_clientbound::<ClientboundSetScorePacket>()
        // ID 109: Skip (SetSimulationDistance)
        .skip_clientbound(1)
        // ID 110: SetSubtitleText
        .register_clientbound::<ClientboundSetSubtitleTextPacket>()
        // ID 111: SetTime
        .register_clientbound::<ClientboundSetTimePacket>()
        // ID 112: SetTitleText
        .register_clientbound::<ClientboundSetTitleTextPacket>()
        // ID 113: SetTitlesAnimation
        .register_clientbound::<ClientboundSetTitlesAnimationPacket>()
        // ID 114: SoundEntity
        .register_clientbound::<ClientboundSoundEntityPacket>()
        // ID 115: Sound
        .register_clientbound::<ClientboundSoundPacket>()
        // ID 116: StartConfiguration
        .register_clientbound::<ClientboundStartConfigurationPacket>()
        // ID 117: StopSound
        .register_clientbound::<ClientboundStopSoundPacket>()
        // ID 118: Skip (StoreCookie)
        .skip_clientbound(1)
        // ID 119: SystemChat
        .register_clientbound::<ClientboundSystemChatPacket>()
        // IDs 120-121: Skip (TabList, TagQuery)
        .skip_clientbound(2)
        // ID 122: TakeItemEntity
        .register_clientbound::<ClientboundTakeItemEntityPacket>()
        // ID 123: TeleportEntity
        .register_clientbound::<ClientboundTeleportEntityPacket>()
        // ID 124: Skip (TestInstanceBlockStatus)
        .skip_clientbound(1)
        // ID 125: TickingState
        .register_clientbound::<ClientboundTickingStatePacket>()
        // ID 126: TickingStep
        .register_clientbound::<ClientboundTickingStepPacket>()
        // ID 127: Transfer
        .register_clientbound::<ClientboundTransferPacket>()
        // ID 128: UpdateAdvancements
        .register_clientbound::<ClientboundUpdateAdvancementsPacket>()
        // ID 129: UpdateAttributes
        .register_clientbound::<ClientboundUpdateAttributesPacket>()
        // ID 130: UpdateMobEffect
        .register_clientbound::<ClientboundUpdateMobEffectPacket>()
        // ID 131: UpdateRecipes
        .register_clientbound::<ClientboundUpdateRecipesPacket>()
        // ID 132: UpdateTags
        .register_clientbound::<ClientboundUpdateTagsPacket>()
        // IDs 133-135: Skip (ProjectilePower, CustomReportDetails, ServerLinks)
        .skip_clientbound(3)
        // ID 136: TrackedWaypoint
        .register_clientbound::<ClientboundTrackedWaypointPacket>()
        // ID 137: ClearDialog
        .register_clientbound::<ClientboundClearDialogPacket>()
        // ID 138: ShowDialogGame
        .register_clientbound::<ClientboundShowDialogGamePacket>()
        // === Serverbound packets ===
        // IDs based on MCProtocolLib for 1.21.4
        // ID 0: AcceptTeleportation
        .register_serverbound::<ServerboundAcceptTeleportationPacket>()
        // ID 1: Skip (BlockEntityTagQuery)
        .skip_serverbound(1)
        // ID 2: SelectBundleItem
        .register_serverbound::<ServerboundSelectBundleItemPacket>()
        // ID 3: Skip (ChangeDifficulty)
        .skip_serverbound(1)
        // ID 4: ChangeGameMode
        .register_serverbound::<ServerboundChangeGameModePacket>()
        // ID 5: Skip (ChatAck)
        .skip_serverbound(1)
        // ID 6: ChatCommand
        .register_serverbound::<ServerboundChatCommandPacket>()
        // ID 7: Skip (ChatCommandSigned)
        .skip_serverbound(1)
        // ID 8: Chat
        .register_serverbound::<ServerboundChatPacket>()
        // ID 9: Skip (ChatSessionUpdate)
        .skip_serverbound(1)
        // ID 10: ChunkBatchReceived
        .register_serverbound::<ServerboundChunkBatchReceivedPacket>()
        // ID 11: ClientCommand
        .register_serverbound::<ServerboundClientCommandPacket>()
        // ID 12: ClientTickEnd
        .register_serverbound::<ServerboundClientTickEndPacket>()
        // ID 13: ClientInformation
        .register_serverbound::<ServerboundClientInformationPacket>()
        // ID 14: Skip (CommandSuggestion)
        .skip_serverbound(1)
        // ID 15: ConfigurationAcknowledged
        .register_serverbound::<ServerboundConfigurationAcknowledgedPacket>()
        // ID 16: ContainerButtonClick
        .register_serverbound::<ServerboundContainerButtonClickPacket>()
        // ID 17: ContainerClick
        .register_serverbound::<ServerboundContainerClickPacket>()
        // ID 18: ContainerClose
        .register_serverbound::<ServerboundContainerClosePacket>()
        // ID 19: ContainerSlotStateChanged
        .register_serverbound::<ServerboundContainerSlotStateChangedPacket>()
        // ID 20: CookieResponse
        .register_serverbound::<ServerboundCookieResponsePacket>()
        // ID 21: CustomPayload
        .register_serverbound::<ServerboundCustomPayloadPacket>()
        // ID 22: Skip (DebugSubscriptionRequest)
        .skip_serverbound(1)
        // ID 23: EditBook
        .register_serverbound::<ServerboundEditBookPacket>()
        // ID 24: Skip (EntityTagQuery)
        .skip_serverbound(1)
        // ID 25: Interact
        .register_serverbound::<ServerboundInteractPacket>()
        // ID 26: Skip (JigsawGenerate)
        .skip_serverbound(1)
        // ID 27: KeepAlive
        .register_serverbound::<ServerboundKeepAlivePacket>()
        // ID 28: Skip (LockDifficulty)
        .skip_serverbound(1)
        // ID 29: MovePlayerPos
        .register_serverbound::<ServerboundMovePlayerPosPacket>()
        // ID 30: MovePlayerPosRot
        .register_serverbound::<ServerboundMovePlayerPosRotPacket>()
        // ID 31: MovePlayerRot
        .register_serverbound::<ServerboundMovePlayerRotPacket>()
        // ID 32: MovePlayerStatusOnly
        .register_serverbound::<ServerboundMovePlayerStatusOnlyPacket>()
        // ID 33: MoveVehicle
        .register_serverbound::<ServerboundMoveVehiclePacket>()
        // ID 34: PaddleBoat
        .register_serverbound::<ServerboundPaddleBoatPacket>()
        // ID 35: PickItemFromBlock
        .register_serverbound::<ServerboundPickItemFromBlockPacket>()
        // ID 36: PickItemFromEntity
        .register_serverbound::<ServerboundPickItemFromEntityPacket>()
        // ID 37: Skip (PingRequest)
        .skip_serverbound(1)
        // ID 38: Skip (PlaceRecipe)
        .skip_serverbound(1)
        // ID 39: PlayerAbilities
        .register_serverbound::<ServerboundPlayerAbilitiesPacket>()
        // ID 40: PlayerAction
        .register_serverbound::<ServerboundPlayerActionPacket>()
        // ID 41: PlayerCommand
        .register_serverbound::<ServerboundPlayerCommandPacket>()
        // ID 42: PlayerInput
        .register_serverbound::<ServerboundPlayerInputPacket>()
        // ID 43: PlayerLoaded
        .register_serverbound::<ServerboundPlayerLoadedPacket>()
        // ID 44: Pong
        .register_serverbound::<ServerboundPongPacket>()
        // ID 45: RecipeBookChangeSettings
        .register_serverbound::<ServerboundRecipeBookChangeSettingsPacket>()
        // ID 46: Skip (RecipeBookSeenRecipe)
        .skip_serverbound(1)
        // ID 47: RenameItem
        .register_serverbound::<ServerboundRenameItemPacket>()
        // ID 48: ResourcePack
        .register_serverbound::<ServerboundResourcePackResponsePacket>()
        // ID 49: Skip (SeenAdvancements)
        .skip_serverbound(1)
        // ID 50: SelectTrade
        .register_serverbound::<ServerboundSelectTradePacket>()
        // ID 51: SetBeacon
        .register_serverbound::<ServerboundSetBeaconPacket>()
        // ID 52: SetCarriedItem
        .register_serverbound::<ServerboundSetCarriedItemPacket>()
        // ID 53: SetCommandBlock
        .register_serverbound::<ServerboundSetCommandBlockPacket>()
        // ID 54: SetCommandMinecart
        .register_serverbound::<ServerboundSetCommandMinecartPacket>()
        // ID 55: SetCreativeModeSlot
        .register_serverbound::<ServerboundSetCreativeModeSlotPacket>()
        // ID 56: SetJigsawBlock
        .register_serverbound::<ServerboundSetJigsawBlockPacket>()
        // ID 57: Skip (SetStructureBlock)
        .skip_serverbound(1)
        // ID 58: Skip (SetTestBlock)
        .skip_serverbound(1)
        // ID 59: SignUpdate
        .register_serverbound::<ServerboundSignUpdatePacket>()
        // ID 60: Swing
        .register_serverbound::<ServerboundSwingPacket>()
        // ID 61: Skip (TeleportToEntity)
        .skip_serverbound(1)
        // ID 62: Skip (TestInstanceBlockAction)
        .skip_serverbound(1)
        // ID 63: UseItemOn
        .register_serverbound::<ServerboundUseItemOnPacket>()
        // ID 64: UseItem
        .register_serverbound::<ServerboundUseItemPacket>()
        // ID 65: CustomClickAction
        .register_serverbound::<ServerboundCustomClickActionPacket>()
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
            registry.get_clientbound_id::<ClientboundLevelParticlesPacket>(),
            Some(46)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundLoginPacket>(),
            Some(48)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMapItemDataPacket>(),
            Some(49)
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
            registry.get_clientbound_id::<ClientboundMoveMinecartPacket>(),
            Some(53)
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
            registry.get_clientbound_id::<ClientboundTransferPacket>(),
            Some(127)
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
            registry.get_clientbound_id::<ClientboundSoundEntityPacket>(),
            Some(114)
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
            Some(57)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundOpenSignEditorPacket>(),
            Some(58)
        );
        // Vehicle packet
        assert_eq!(
            registry.get_clientbound_id::<ClientboundMoveVehiclePacket>(),
            Some(55)
        );
        // Scoreboard packets
        assert_eq!(
            registry.get_clientbound_id::<ClientboundResetScorePacket>(),
            Some(77)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetDisplayObjectivePacket>(),
            Some(96)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetObjectivePacket>(),
            Some(104)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetPlayerTeamPacket>(),
            Some(107)
        );
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSetScorePacket>(),
            Some(108)
        );
        // Resource pack packet
        assert_eq!(
            registry.get_clientbound_id::<ClientboundResourcePackPushPacket>(),
            Some(79)
        );
        // Advancements packet
        assert_eq!(
            registry.get_clientbound_id::<ClientboundSelectAdvancementsTabPacket>(),
            Some(83)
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
