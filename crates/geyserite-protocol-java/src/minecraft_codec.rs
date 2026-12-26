//! Minecraft protocol codec definition
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java
//!
//! This module defines the protocol codec for Minecraft 26.4.1 (protocol version 779).
//! Packet IDs are determined by registration order, matching MCProtocolLib exactly.

use std::sync::LazyLock;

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

/// Protocol version for Minecraft 26.4.1
pub const PROTOCOL_VERSION: i32 = 779;

/// Minecraft version string
pub const MINECRAFT_VERSION: &str = "26.4.1";

/// The global Minecraft codec for protocol version 779 (26.4.1)
///
/// Packet IDs are assigned by registration order, matching MCProtocolLib.
pub static MINECRAFT_CODEC: LazyLock<ProtocolCodec> = LazyLock::new(|| {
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
        .register_serverbound::<ClientIntentionPacket>()
}

/// Build the STATUS state packet registry
fn status_state_registry() -> MinecraftPacketRegistryBuilder {
    MinecraftPacketRegistryBuilder::new()
        // === Clientbound packets ===
        .register_clientbound::<ClientboundStatusResponsePacket>()
        .register_clientbound::<ClientboundPongResponsePacket>()
        // === Serverbound packets ===
        .register_serverbound::<ServerboundStatusRequestPacket>()
        .register_serverbound::<ServerboundPingRequestPacket>()
}

/// Build the LOGIN state packet registry
///
/// Packet registration order MUST match MinecraftCodec.java exactly.
fn login_state_registry() -> MinecraftPacketRegistryBuilder {
    MinecraftPacketRegistryBuilder::new()
        // === Clientbound packets ===
        .register_clientbound::<ClientboundLoginDisconnectPacket>()
        .register_clientbound::<ClientboundKeyPacket>()
        .register_clientbound::<ClientboundLoginFinishedPacket>()
        .register_clientbound::<ClientboundSetupCompressionPacket>()
        .register_clientbound::<ClientboundCustomQueryPacket>()
        .register_clientbound::<ClientboundCookieRequestPacket>()
        .register_clientbound::<ClientboundApplyOptionsPacket>()
        // === Serverbound packets ===
        .register_serverbound::<ServerboundLoginHelloPacket>()
        .register_serverbound::<ServerboundKeyPacket>()
        .register_serverbound::<ServerboundCustomQueryAnswerPacket>()
        .register_serverbound::<ServerboundLoginAcknowledgedPacket>()
        .register_serverbound::<ServerboundCookieResponsePacket>()
        .register_serverbound::<ServerboundOptionsAppliedPacket>()
}

/// Build the CONFIGURATION state packet registry
///
/// Packet registration order MUST match MinecraftCodec.java exactly.
fn configuration_state_registry() -> MinecraftPacketRegistryBuilder {
    MinecraftPacketRegistryBuilder::new()
        // === Clientbound packets ===
        .register_clientbound::<ClientboundCookieRequestPacket>()
        .register_clientbound::<ClientboundCustomPayloadPacket>()
        .register_clientbound::<ClientboundDisconnectPacket>()
        .register_clientbound::<ClientboundFinishConfigurationPacket>()
        .register_clientbound::<ClientboundKeepAlivePacket>()
        .register_clientbound::<ClientboundPingPacket>()
        .register_clientbound::<ClientboundResetChatPacket>()
        .register_clientbound::<ClientboundRegistryDataPacket>()
        .register_clientbound::<ClientboundResourcePackPopPacket>()
        .register_clientbound::<ClientboundResourcePackPushPacket>()
        .register_clientbound::<ClientboundPostEffectsPacket>()
        .register_clientbound::<ClientboundStoreCookiePacket>()
        .register_clientbound::<ClientboundTransferPacket>()
        .register_clientbound::<ClientboundUpdateEnabledFeaturesPacket>()
        .register_clientbound::<ClientboundUpdateTagsPacket>()
        .register_clientbound::<ClientboundSelectKnownPacksPacket>()
        .register_clientbound::<ClientboundCustomReportDetailsPacket>()
        .register_clientbound::<ClientboundServerLinksPacket>()
        .register_clientbound::<ClientboundClearDialogPacket>()
        .register_clientbound::<ClientboundShowDialogConfigurationPacket>()
        .register_clientbound::<ClientboundCodeOfConductPacket>()
        .register_clientbound::<ClientboundCommandsPacket>()
        // === Serverbound packets ===
        .register_serverbound::<ServerboundClientInformationPacket>()
        .register_serverbound::<ServerboundCookieResponsePacket>()
        .register_serverbound::<ServerboundCustomPayloadPacket>()
        .register_serverbound::<ServerboundFinishConfigurationPacket>()
        .register_serverbound::<ServerboundKeepAlivePacket>()
        .register_serverbound::<ServerboundPongPacket>()
        .register_serverbound::<ServerboundResourcePackResponsePacket>()
        .register_serverbound::<ServerboundSelectKnownPacksPacket>()
        .register_serverbound::<ServerboundCustomClickActionPacket>()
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
        .register_clientbound::<ClientboundDelimiterPacket>()
        .register_clientbound::<ClientboundAddEntityPacket>()
        .register_clientbound::<ClientboundAddEntityMotionPacket>()
        .register_clientbound::<ClientboundAnimatePacket>()
        .register_clientbound::<ClientboundAwardStatsPacket>()
        .register_clientbound::<ClientboundBlockChangedAckPacket>()
        .register_clientbound::<ClientboundBlockDestructionPacket>()
        .register_clientbound::<ClientboundBlockEntityDataPacket>()
        .register_clientbound::<ClientboundBlockEventPacket>()
        .register_clientbound::<ClientboundBlockUpdatePacket>()
        .register_clientbound::<ClientboundBossEventPacket>()
        .register_clientbound::<ClientboundChangeDifficultyPacket>()
        .register_clientbound::<ClientboundChunkBatchFinishedPacket>()
        .register_clientbound::<ClientboundChunkBatchStartPacket>()
        .register_clientbound::<ClientboundChunksBiomesPacket>()
        .register_clientbound::<ClientboundClearTitlesPacket>()
        .register_clientbound::<ClientboundCommandSuggestionsPacket>()
        .register_clientbound::<ClientboundCommandsPacket>()
        .register_clientbound::<ClientboundContainerClosePacket>()
        .register_clientbound::<ClientboundContainerSetContentPacket>()
        .register_clientbound::<ClientboundContainerSetDataPacket>()
        .register_clientbound::<ClientboundContainerSetSlotPacket>()
        .register_clientbound::<ClientboundCookieRequestPacket>()
        .register_clientbound::<ClientboundCooldownPacket>()
        .register_clientbound::<ClientboundCustomChatCompletionsPacket>()
        .register_clientbound::<ClientboundCustomPayloadPacket>()
        .register_clientbound::<ClientboundDamageEventPacket>()
        .register_clientbound::<ClientboundDebugBlockValuePacket>()
        .register_clientbound::<ClientboundDebugChunkValuePacket>()
        .register_clientbound::<ClientboundDebugEntityValuePacket>()
        .register_clientbound::<ClientboundDebugEventPacket>()
        .register_clientbound::<ClientboundDebugSamplePacket>()
        .register_clientbound::<ClientboundDeleteChatPacket>()
        .register_clientbound::<ClientboundDisconnectPacket>()
        .register_clientbound::<ClientboundDisguisedChatPacket>()
        .register_clientbound::<ClientboundEntityEventPacket>()
        .register_clientbound::<ClientboundEntityPositionSyncPacket>()
        .register_clientbound::<ClientboundExplodePacket>()
        .register_clientbound::<ClientboundAddTransientBlockPacket>()
        .register_clientbound::<ClientboundForgetLevelChunkPacket>()
        .register_clientbound::<ClientboundGameEventPacket>()
        .register_clientbound::<ClientboundGameRuleValuesPacket>()
        .register_clientbound::<ClientboundGameTestHighlightPosPacket>()
        .register_clientbound::<ClientboundMountScreenOpenPacket>()
        .register_clientbound::<ClientboundHurtAnimationPacket>()
        .register_clientbound::<ClientboundInitializeBorderPacket>()
        .register_clientbound::<ClientboundKeepAlivePacket>()
        .register_clientbound::<ClientboundLevelChunkWithLightPacket>()
        .register_clientbound::<ClientboundLevelEventPacket>()
        .register_clientbound::<ClientboundLevelParticlesPacket>()
        .register_clientbound::<ClientboundLightUpdatePacket>()
        .register_clientbound::<ClientboundLoginPacket>()
        .register_clientbound::<ClientboundLowDiskSpaceWarningPacket>()
        .register_clientbound::<ClientboundMapItemDataPacket>()
        .register_clientbound::<ClientboundMerchantOffersPacket>()
        .register_clientbound::<ClientboundMoveEntityPosPacket>()
        .register_clientbound::<ClientboundMoveEntityPosRotPacket>()
        .register_clientbound::<ClientboundMoveMinecartPacket>()
        .register_clientbound::<ClientboundMoveEntityRotPacket>()
        .register_clientbound::<ClientboundMoveVehiclePacket>()
        .register_clientbound::<ClientboundOpenBookPacket>()
        .register_clientbound::<ClientboundOpenScreenPacket>()
        .register_clientbound::<ClientboundOpenSignEditorPacket>()
        .register_clientbound::<ClientboundPingPacket>()
        .register_clientbound::<ClientboundPongResponsePacket>()
        .register_clientbound::<ClientboundPlaceGhostRecipePacket>()
        .register_clientbound::<ClientboundPlayerAbilitiesPacket>()
        .register_clientbound::<ClientboundPlayerChatPacket>()
        .register_clientbound::<ClientboundPlayerCombatEndPacket>()
        .register_clientbound::<ClientboundPlayerCombatEnterPacket>()
        .register_clientbound::<ClientboundPlayerCombatKillPacket>()
        .register_clientbound::<ClientboundPlayerInfoRemovePacket>()
        .register_clientbound::<ClientboundPlayerInfoUpdatePacket>()
        .register_clientbound::<ClientboundPlayerLookAtPacket>()
        .register_clientbound::<ClientboundPlayerPositionPacket>()
        .register_clientbound::<ClientboundPlayerRotationPacket>()
        .register_clientbound::<ClientboundRecipeBookAddPacket>()
        .register_clientbound::<ClientboundRecipeBookRemovePacket>()
        .register_clientbound::<ClientboundRecipeBookSettingsPacket>()
        .register_clientbound::<ClientboundRemoveEntitiesPacket>()
        .register_clientbound::<ClientboundRemoveMobEffectPacket>()
        .register_clientbound::<ClientboundResetScorePacket>()
        .register_clientbound::<ClientboundResourcePackPopPacket>()
        .register_clientbound::<ClientboundResourcePackPushPacket>()
        .register_clientbound::<ClientboundPostEffectsPacket>()
        .register_clientbound::<ClientboundRespawnPacket>()
        .register_clientbound::<ClientboundRotateHeadPacket>()
        .register_clientbound::<ClientboundSectionBlocksUpdatePacket>()
        .register_clientbound::<ClientboundSelectAdvancementsTabPacket>()
        .register_clientbound::<ClientboundServerDataPacket>()
        .register_clientbound::<ClientboundSetActionBarTextPacket>()
        .register_clientbound::<ClientboundSetBorderCenterPacket>()
        .register_clientbound::<ClientboundSetBorderLerpSizePacket>()
        .register_clientbound::<ClientboundSetBorderSizePacket>()
        .register_clientbound::<ClientboundSetBorderWarningDelayPacket>()
        .register_clientbound::<ClientboundSetBorderWarningDistancePacket>()
        .register_clientbound::<ClientboundSetCameraPacket>()
        .register_clientbound::<ClientboundSetChunkCacheCenterPacket>()
        .register_clientbound::<ClientboundSetChunkCacheRadiusPacket>()
        .register_clientbound::<ClientboundSetCursorItemPacket>()
        .register_clientbound::<ClientboundSetDefaultSpawnPositionPacket>()
        .register_clientbound::<ClientboundSetDisplayObjectivePacket>()
        .register_clientbound::<ClientboundSetEntityDataPacket>()
        .register_clientbound::<ClientboundSetEntityLinkPacket>()
        .register_clientbound::<ClientboundSetEntityMotionPacket>()
        .register_clientbound::<ClientboundSetEquipmentPacket>()
        .register_clientbound::<ClientboundSetExperiencePacket>()
        .register_clientbound::<ClientboundSetHealthPacket>()
        .register_clientbound::<ClientboundSetHeldSlotPacket>()
        .register_clientbound::<ClientboundSetObjectivePacket>()
        .register_clientbound::<ClientboundSetPassengersPacket>()
        .register_clientbound::<ClientboundSetPlayerInventoryPacket>()
        .register_clientbound::<ClientboundSetPlayerTeamPacket>()
        .register_clientbound::<ClientboundSetScorePacket>()
        .register_clientbound::<ClientboundSetSimulationDistancePacket>()
        .register_clientbound::<ClientboundSetSubtitleTextPacket>()
        .register_clientbound::<ClientboundSetTimePacket>()
        .register_clientbound::<ClientboundSetTitleTextPacket>()
        .register_clientbound::<ClientboundSetTitlesAnimationPacket>()
        .register_clientbound::<ClientboundSoundEntityPacket>()
        .register_clientbound::<ClientboundSoundPacket>()
        .register_clientbound::<ClientboundStartConfigurationPacket>()
        .register_clientbound::<ClientboundStopSoundPacket>()
        .register_clientbound::<ClientboundStoreCookiePacket>()
        .register_clientbound::<ClientboundSwingAnimationPacket>()
        .register_clientbound::<ClientboundSystemChatPacket>()
        .register_clientbound::<ClientboundTabListPacket>()
        .register_clientbound::<ClientboundTagQueryPacket>()
        .register_clientbound::<ClientboundTakeItemEntityPacket>()
        .register_clientbound::<ClientboundTeleportEntityPacket>()
        .register_clientbound::<ClientboundTestInstanceBlockStatus>()
        .register_clientbound::<ClientboundTickingStatePacket>()
        .register_clientbound::<ClientboundTickingStepPacket>()
        .register_clientbound::<ClientboundTransferPacket>()
        .register_clientbound::<ClientboundUpdateAdvancementsPacket>()
        .register_clientbound::<ClientboundUpdateAttributesPacket>()
        .register_clientbound::<ClientboundUpdateMobEffectPacket>()
        .register_clientbound::<ClientboundUpdateRecipesPacket>()
        .register_clientbound::<ClientboundUpdateTagsPacket>()
        .register_clientbound::<ClientboundProjectilePowerPacket>()
        .register_clientbound::<ClientboundCustomReportDetailsPacket>()
        .register_clientbound::<ClientboundServerLinksPacket>()
        .register_clientbound::<ClientboundTrackedWaypointPacket>()
        .register_clientbound::<ClientboundClearDialogPacket>()
        .register_clientbound::<ClientboundShowDialogGamePacket>()
        // === Serverbound packets ===
        .register_serverbound::<ServerboundAcceptTeleportationPacket>()
        .register_serverbound::<ServerboundAttackPacket>()
        .register_serverbound::<ServerboundBlockEntityTagQueryPacket>()
        .register_serverbound::<ServerboundSelectBundleItemPacket>()
        .register_serverbound::<ServerboundChangeDifficultyPacket>()
        .register_serverbound::<ServerboundChangeGameModePacket>()
        .register_serverbound::<ServerboundChatAckPacket>()
        .register_serverbound::<ServerboundChatCommandPacket>()
        .register_serverbound::<ServerboundChatCommandSignedPacket>()
        .register_serverbound::<ServerboundChatPacket>()
        .register_serverbound::<ServerboundChatSessionUpdatePacket>()
        .register_serverbound::<ServerboundChunkBatchReceivedPacket>()
        .register_serverbound::<ServerboundClientCommandPacket>()
        .register_serverbound::<ServerboundClientTickEndPacket>()
        .register_serverbound::<ServerboundClientInformationPacket>()
        .register_serverbound::<ServerboundCommandSuggestionPacket>()
        .register_serverbound::<ServerboundConfigurationAcknowledgedPacket>()
        .register_serverbound::<ServerboundContainerButtonClickPacket>()
        .register_serverbound::<ServerboundContainerClickPacket>()
        .register_serverbound::<ServerboundContainerClosePacket>()
        .register_serverbound::<ServerboundContainerSlotStateChangedPacket>()
        .register_serverbound::<ServerboundCookieResponsePacket>()
        .register_serverbound::<ServerboundCustomPayloadPacket>()
        .register_serverbound::<ServerboundDebugSubscriptionRequestPacket>()
        .register_serverbound::<ServerboundEditBookPacket>()
        .register_serverbound::<ServerboundEntityTagQuery>()
        .register_serverbound::<ServerboundInteractPacket>()
        .register_serverbound::<ServerboundJigsawGeneratePacket>()
        .register_serverbound::<ServerboundKeepAlivePacket>()
        .register_serverbound::<ServerboundLockDifficultyPacket>()
        .register_serverbound::<ServerboundMovePlayerPosPacket>()
        .register_serverbound::<ServerboundMovePlayerPosRotPacket>()
        .register_serverbound::<ServerboundMovePlayerRotPacket>()
        .register_serverbound::<ServerboundMovePlayerStatusOnlyPacket>()
        .register_serverbound::<ServerboundMoveVehiclePacket>()
        .register_serverbound::<ServerboundPaddleBoatPacket>()
        .register_serverbound::<ServerboundPickItemFromBlockPacket>()
        .register_serverbound::<ServerboundPickItemFromEntityPacket>()
        .register_serverbound::<ServerboundPingRequestPacket>()
        .register_serverbound::<ServerboundPlaceRecipePacket>()
        .register_serverbound::<ServerboundPlayerAbilitiesPacket>()
        .register_serverbound::<ServerboundPlayerActionPacket>()
        .register_serverbound::<ServerboundPlayerCommandPacket>()
        .register_serverbound::<ServerboundPlayerInputPacket>()
        .register_serverbound::<ServerboundPlayerLoadedPacket>()
        .register_serverbound::<ServerboundPongPacket>()
        .register_serverbound::<ServerboundPunchPacket>()
        .register_serverbound::<ServerboundRecipeBookChangeSettingsPacket>()
        .register_serverbound::<ServerboundRecipeBookSeenRecipePacket>()
        .register_serverbound::<ServerboundRenameItemPacket>()
        .register_serverbound::<ServerboundResourcePackResponsePacket>()
        .register_serverbound::<ServerboundSeenAdvancementsPacket>()
        .register_serverbound::<ServerboundSelectTradePacket>()
        .register_serverbound::<ServerboundSetBeaconPacket>()
        .register_serverbound::<ServerboundSetCarriedItemPacket>()
        .register_serverbound::<ServerboundSetCommandBlockPacket>()
        .register_serverbound::<ServerboundSetCommandMinecartPacket>()
        .register_serverbound::<ServerboundSetCreativeModeSlotPacket>()
        .register_serverbound::<ServerboundSetGameRulePacket>()
        .register_serverbound::<ServerboundSetJigsawBlockPacket>()
        .register_serverbound::<ServerboundSetStructureBlockPacket>()
        .register_serverbound::<ServerboundSetTestBlockPacket>()
        .register_serverbound::<ServerboundSignUpdatePacket>()
        .register_serverbound::<ServerboundSpectatorActionPacket>()
        .register_serverbound::<ServerboundTeleportToEntityPacket>()
        .register_serverbound::<ServerboundTestInstanceBlockActionPacket>()
        .register_serverbound::<ServerboundUseItemOnPacket>()
        .register_serverbound::<ServerboundUseItemPacket>()
        .register_serverbound::<ServerboundCustomClickActionPacket>()
}
