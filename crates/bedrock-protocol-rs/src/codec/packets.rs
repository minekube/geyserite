//! The packets of every version: id, name, who receives them, and the versions that have them
//!
//! Taken from the `registerPacket` and `deregisterPacket` calls of Java's `Bedrock_v291` up to
//! `Bedrock_v2259`. Packets that were gone before 26.0 (924), the oldest version that Geyser
//! accepts, are left out unless this crate already had them.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BedrockPacketType.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BedrockPacketType.java

use super::{PacketDefinition, PacketRecipient, PacketRecipient::*};
use crate::packet::*;

macro_rules! packets {
    ($($id:literal $packet:ident $recipient:ident $since:literal .. $($until:literal)?;)*) => {
        pub(super) fn definitions(version: i32) -> Vec<PacketDefinition> {
            let mut packets = Vec::new();
            $(if ($since..$($until)?).contains(&version) {
                packets.push(PacketDefinition::new::<$packet>($id, stringify!($packet), $recipient));
            })*
            packets
        }

        /// Who receives the packet with this id in a version. Nothing has to be made for it, unlike for the codec.
        pub fn packet_recipient(id: u32, version: i32) -> Option<PacketRecipient> {
            match id {
                $($id if ($since..$($until)?).contains(&version) => Some($recipient),)*
                _ => None,
            }
        }

        /// The name of a packet id for logs. The ids 124 and 125 are the ones since 1.12.
        pub fn packet_name(id: u32) -> Option<&'static str> {
            match id {
                $($id => stringify!($packet).strip_suffix("Packet"),)*
                _ => None,
            }
        }

        #[cfg(test)]
        fn own_ids() -> Vec<(u32, u32, &'static str)> {
            vec![$(($id, <$packet as VersionedPacket>::packet_id(), stringify!($packet)),)*]
        }
    };
}

packets! {
    1 LoginPacket Server 291..;
    2 PlayStatusPacket Client 291..;
    3 ServerToClientHandshakePacket Client 291..;
    4 ClientToServerHandshakePacket Server 291..;
    5 DisconnectPacket Both 291..;
    6 ResourcePacksInfoPacket Client 291..;
    7 ResourcePackStackPacket Client 291..;
    8 ResourcePackClientResponsePacket Server 291..;
    9 TextPacket Both 291..;
    10 SetTimePacket Client 291..;
    11 StartGamePacket Client 291..;
    12 AddPlayerPacket Client 291..;
    13 AddEntityPacket Client 291..;
    14 RemoveEntityPacket Client 291..;
    15 AddItemEntityPacket Client 291..;
    16 ServerPlayerPostMovePositionPacket Client 630..;
    17 TakeItemEntityPacket Client 291..;
    18 MoveEntityAbsolutePacket Both 291..;
    19 MovePlayerPacket Both 291..;
    21 UpdateBlockPacket Client 291..;
    22 AddPaintingPacket Client 291..;
    24 LevelSoundEvent1Packet Both 291..786;
    25 LevelEventPacket Client 291..;
    26 BlockEventPacket Client 291..;
    27 EntityEventPacket Both 291..;
    28 MobEffectPacket Client 291..;
    29 UpdateAttributesPacket Client 291..;
    30 InventoryTransactionPacket Both 291..;
    31 MobEquipmentPacket Both 291..;
    32 MobArmorEquipmentPacket Both 291..;
    33 InteractPacket Server 291..;
    34 BlockPickRequestPacket Server 291..;
    35 EntityPickRequestPacket Server 291..;
    36 PlayerActionPacket Both 291..;
    37 EntityFallPacket Server 291..;
    38 HurtArmorPacket Client 291..;
    39 SetEntityDataPacket Both 291..;
    40 SetEntityMotionPacket Both 291..;
    41 SetEntityLinkPacket Both 291..;
    42 SetHealthPacket Client 291..;
    43 SetSpawnPositionPacket Client 291..;
    44 AnimatePacket Both 291..;
    45 RespawnPacket Both 291..;
    46 ContainerOpenPacket Client 291..;
    47 ContainerClosePacket Both 291..;
    48 PlayerHotbarPacket Both 291..;
    49 InventoryContentPacket Client 291..;
    50 InventorySlotPacket Client 291..;
    51 ContainerSetDataPacket Client 291..;
    52 CraftingDataPacket Client 291..;
    53 CraftingEventPacket Both 291..;
    54 GuiDataPickItemPacket Client 291..;
    55 AdventureSettingsPacket Both 291..;
    56 BlockEntityDataPacket Both 291..;
    58 LevelChunkPacket Client 291..;
    59 SetCommandsEnabledPacket Client 291..;
    60 SetDifficultyPacket Both 291..;
    61 ChangeDimensionPacket Client 291..;
    62 SetPlayerGameTypePacket Both 291..;
    63 PlayerListPacket Client 291..;
    64 SimpleEventPacket Both 291..;
    65 EventPacket Client 291..;
    66 SpawnExperienceOrbPacket Client 291..;
    67 ClientboundMapItemDataPacket Client 291..;
    68 MapInfoRequestPacket Server 291..;
    69 RequestChunkRadiusPacket Server 291..;
    70 ChunkRadiusUpdatedPacket Client 291..;
    72 GameRulesChangedPacket Client 291..;
    73 CameraPacket Client 291..;
    74 BossEventPacket Both 291..;
    75 ShowCreditsPacket Both 291..;
    76 AvailableCommandsPacket Client 291..;
    77 CommandRequestPacket Server 291..;
    78 CommandBlockUpdatePacket Server 291..;
    79 CommandOutputPacket Client 291..;
    80 UpdateTradePacket Client 291..;
    81 UpdateEquipPacket Client 291..;
    82 ResourcePackDataInfoPacket Client 291..;
    83 ResourcePackChunkDataPacket Client 291..;
    84 ResourcePackChunkRequestPacket Server 291..;
    85 TransferPacket Client 291..;
    86 PlaySoundPacket Client 291..;
    87 StopSoundPacket Client 291..;
    88 SetTitlePacket Client 291..;
    89 AddBehaviorTreePacket Client 291..;
    90 StructureBlockUpdatePacket Server 291..;
    91 ShowStoreOfferPacket Client 291..;
    92 PurchaseReceiptPacket Server 291..;
    93 PlayerSkinPacket Both 291..;
    94 SubClientLoginPacket Server 291..;
    95 AutomationClientConnectPacket Client 291..;
    96 SetLastHurtByPacket Client 291..;
    97 BookEditPacket Server 291..;
    98 NpcRequestPacket Server 291..;
    99 PhotoTransferPacket Client 291..;
    100 ModalFormRequestPacket Client 291..;
    101 ModalFormResponsePacket Server 291..;
    102 ServerSettingsRequestPacket Server 291..;
    103 ServerSettingsResponsePacket Client 291..;
    104 ShowProfilePacket Client 291..;
    105 SetDefaultGameTypePacket Both 291..;
    106 RemoveObjectivePacket Client 291..;
    107 SetDisplayObjectivePacket Client 291..;
    108 SetScorePacket Client 291..;
    109 LabTablePacket Both 291..;
    110 UpdateBlockSyncedPacket Client 291..;
    111 MoveEntityDeltaPacket Client 291..;
    112 SetScoreboardIdentityPacket Client 291..;
    113 SetLocalPlayerAsInitializedPacket Server 291..;
    114 UpdateSoftEnumPacket Client 291..;
    115 NetworkStackLatencyPacket Both 291..;
    117 ScriptCustomEventPacket Both 291..594;
    118 SpawnParticleEffectPacket Client 313..;
    119 AvailableEntityIdentifiersPacket Client 313..;
    120 LevelSoundEvent2Packet Both 313..786;
    121 NetworkChunkPublisherUpdatePacket Client 313..;
    122 BiomeDefinitionListPacket Client 313..;
    123 LevelSoundEventPacket Both 332..;
    124 LevelEventGenericPacket Client 361..;
    125 LecternUpdatePacket Server 361..;
    129 ClientCacheStatusPacket Server 361..;
    130 OnScreenTextureAnimationPacket Client 354..;
    131 MapCreateLockedCopyPacket Server 354..;
    132 StructureTemplateDataRequestPacket Server 361..;
    133 StructureTemplateDataResponsePacket Client 361..;
    134 UpdateBlockPropertiesPacket Client 361..;
    135 ClientCacheBlobStatusPacket Server 361..;
    136 ClientCacheMissResponsePacket Client 361..;
    137 EducationSettingsPacket Client 388..;
    138 EmotePacket Both 388..;
    139 MultiplayerSettingsPacket Both 388..;
    140 SettingsCommandPacket Server 388..;
    141 AnvilDamagePacket Server 388..;
    142 CompletedUsingItemPacket Client 388..;
    143 NetworkSettingsPacket Client 388..;
    144 PlayerAuthInputPacket Server 388..;
    145 CreativeContentPacket Client 407..;
    146 PlayerEnchantOptionsPacket Client 407..;
    147 ItemStackRequestPacket Server 407..;
    148 ItemStackResponsePacket Client 407..;
    149 PlayerArmorDamagePacket Client 407..;
    150 CodeBuilderPacket Client 407..;
    151 UpdatePlayerGameTypePacket Client 407..;
    152 EmoteListPacket Both 407..;
    153 PositionTrackingDBServerBroadcastPacket Client 407..;
    154 PositionTrackingDBClientRequestPacket Server 407..;
    155 DebugInfoPacket Both 407..;
    156 PacketViolationWarningPacket Server 407..;
    157 MotionPredictionHintsPacket Client 419..;
    158 AnimateEntityPacket Client 419..;
    159 CameraShakePacket Client 419..;
    160 PlayerFogPacket Client 419..;
    161 CorrectPlayerMovePredictionPacket Client 419..;
    162 ItemComponentPacket Client 419..;
    163 FilterTextPacket Both 422..671;
    164 ClientboundDebugRendererPacket Client 428..;
    165 SyncEntityPropertyPacket Client 440..;
    166 AddVolumeEntityPacket Client 440..2259;
    167 RemoveVolumeEntityPacket Client 440..2259;
    168 SimulationTypePacket Client 448..;
    169 NpcDialoguePacket Client 448..;
    170 EduUriResourcePacket Client 465..;
    171 CreatePhotoPacket Server 465..;
    172 UpdateSubChunkBlocksPacket Client 465..;
    173 PhotoInfoRequestPacket Server 471..;
    174 SubChunkPacket Client 471..;
    175 SubChunkRequestPacket Server 471..;
    176 PlayerStartItemCooldownPacket Client 486..;
    177 ScriptMessagePacket Both 486..;
    178 CodeBuilderSourcePacket Server 486..;
    179 TickingAreasLoadStatusPacket Client 503..;
    180 DimensionDataPacket Client 503..;
    181 AgentActionEventPacket Client 503..;
    182 ChangeMobPropertyPacket Client 503..;
    183 LessonProgressPacket Client 527..;
    184 RequestAbilityPacket Server 527..;
    185 RequestPermissionsPacket Server 527..;
    186 ToastRequestPacket Client 527..;
    187 UpdateAbilitiesPacket Client 534..;
    188 UpdateAdventureSettingsPacket Client 534..;
    189 DeathInfoPacket Client 534..;
    190 EditorNetworkPacket Both 534..;
    191 FeatureRegistryPacket Client 544..;
    192 ServerStatsPacket Client 554..;
    193 RequestNetworkSettingsPacket Server 554..;
    194 GameTestRequestPacket Server 554..;
    195 GameTestResultsPacket Client 554..;
    196 UpdateClientInputLocksPacket Client 560..;
    197 ClientCheatAbilityPacket Client 567..;
    198 CameraPresetsPacket Client 575..;
    199 UnlockedRecipesPacket Client 575..;
    300 CameraInstructionPacket Client 575..;
    302 TrimDataPacket Client 582..;
    303 OpenSignPacket Client 582..;
    304 AgentAnimationPacket Client 594..;
    305 RefreshEntitlementsPacket Server 618..;
    306 ToggleCrafterSlotRequestPacket Server 630..;
    307 SetPlayerInventoryOptionsPacket Both 630..;
    308 SetHudPacket Client 649..;
    309 AwardAchievementPacket Client 685..;
    310 ClientboundCloseFormPacket Client 686..;
    312 ServerboundLoadingScreenPacket Server 712..;
    313 JigsawStructureDataPacket Client 712..;
    314 CurrentStructureFeaturePacket Client 712..;
    315 ServerboundDiagnosticsPacket Server 712..;
    316 CameraAimAssistPacket Client 729..;
    317 ContainerRegistryCleanupPacket Client 729..;
    318 MovementEffectPacket Client 748..;
    320 CameraAimAssistPresetsPacket Client 766..;
    321 CameraAimAssistInstructionPacket Server 776..;
    322 MovementPredictionSyncPacket Server 776..;
    323 UpdateClientOptionsPacket Server 786..;
    324 PlayerVideoCapturePacket Client 786..;
    325 PlayerUpdateEntityOverridesPacket Client 786..;
    326 PlayerLocationPacket Both 800..;
    327 ClientboundControlSchemeSetPacket Client 800..;
    328 DebugDrawerPacket Client 818..;
    329 ServerboundPackSettingChangePacket Server 844..;
    330 ClientboundDataStorePacket Client 898..;
    331 GraphicsParameterOverridePacket Client 859..;
    332 ServerboundDataStorePacket Server 898..;
    333 ClientboundDataDrivenUIShowScreenPacket Client 924..;
    334 ClientboundDataDrivenUICloseScreenPacket Client 924..;
    335 ClientboundDataDrivenUIReloadPacket Client 924..;
    336 ClientboundTextureShiftPacket Client 924..;
    337 VoxelShapesPacket Client 924..;
    338 CameraSplinePacket Client 924..;
    339 CameraAimAssistActorPriorityPacket Client 924..;
    340 ResourcePacksReadyForValidationPacket Server 944..;
    341 LocatorBarPacket Client 944..;
    342 PartyChangedPacket Server 944..;
    343 ServerboundDataDrivenScreenClosedPacket Server 944..;
    344 SyncWorldClocksPacket Client 944..;
    345 ClientboundAttributeLayerSyncPacket Client 944..;
    346 ServerStoreInfoPacket Client 975..;
    347 ServerPresenceInfoPacket Client 975..;
    348 ClientboundUpdateSoundDataPacket Client 1001..;
    349 SendPartyDestinationCookiePacket Client 1001..;
    350 PartyDestinationCookieResponsePacket Server 1001..;
    351 SetPlayerFurnaceOptionsPacket Both 2193..;
    352 RecordStartedPacket Client 2193..;
    353 ClientboundMatchmakingStatePacket Client 2225..;
    354 ServerboundStonecutterSetRecipePacket Server 2225..;
    355 ClientboundStonecutterSetRecipePacket Client 2225..;
    356 ServerboundMatchmakingCancelPacket Server 2225..;
    357 SetPassengerOfBlockPacket Both 2225..;
    358 ServerboundCursorItemDragPacket Server 2225..;
    359 ClientboundPlayAudioContentPacket Client 2225..;
    360 ServerboundRegisterAudioContentPacket Server 2225..;
    361 ChatPacket Both 2259..;
    362 ServerboundRequestOnlineMusicPlaybackPacket Server 2259..;
    363 ClientboundOnlineMusicPlaybackResponsePacket Client 2259..;
    364 PlayerToggleArmorVisibilityRequestPacket Server 2259..;
    365 ClientboundMusicPlaybackFailurePacket Client 2259..;
    366 VirtualContainerOpenPacket Client 2259..;
    367 VirtualContainerClosePacket Both 2259..;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packet_has_the_recipient_of_its_codec() {
        for codec in crate::codec::codecs() {
            for id in 0..500 {
                let recipient = packet_recipient(id, codec.protocol_version);
                assert_eq!(
                    recipient,
                    codec.definition(id).map(|it| it.recipient),
                    "{id} of {}",
                    codec.protocol_version
                );
            }
        }
    }

    #[test]
    fn every_packet_writes_the_id_it_is_registered_with() {
        let wrong: Vec<_> = own_ids().into_iter().filter(|(id, own, _)| id != own).collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}
