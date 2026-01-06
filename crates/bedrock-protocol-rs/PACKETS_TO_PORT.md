# Bedrock Packets to Port

Generated from Geyser standalone dependency analysis (report.json).
These are all Bedrock packets that Geyser uses.

## Statistics
- **Total packets to port:** 106
- **Ported to bedrock-protocol-rs:** 75 (✅ Done)
- **Remaining to port:** 31 (🟣 Agent-E)
- **Source:** CloudburstMC/Protocol 3.0 branch

## Migration Statistics (Legacy → New Crate)
- **Total packets using legacy `bedrockrs_proto::v786`:** ~65
- **Already migrated or not used:** ~55
- **High-priority migrations:** TextPacket, SetTitlePacket, MovePlayerPacket, DisconnectPacket, AnimatePacket

The Migration column tracks whether geyserite-core still uses the legacy `bedrockrs_proto::v786`
crate for a packet. Migrating means updating geyserite-core imports to use `bedrock_protocol_rs` instead.

### Migration Blocker: GamePackets Enum

**IMPORTANT:** Direct migration is currently blocked because:
1. `GeyserSession::queue_upstream_packet()` takes `bedrockrs_proto::v786::GamePackets`
2. All outgoing packets must be wrapped in this enum
3. The new `bedrock_protocol_rs` packets are standalone and don't integrate with `GamePackets`

**To enable migration**, one of these approaches is needed:
- A: Update `GamePackets` enum to include bedrock-protocol-rs packet types
- B: Create adapter layer to convert between packet formats at send time
- C: Migrate entire network layer to use bedrock-protocol-rs for serialization

## Java Source Location
```
../cloudburst-protocol-eval/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/
```

## Serializers Location (for version-specific logic)
```
../cloudburst-protocol-eval/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v*/serializer/
```

## Packet List

**Migration Legend:**
- ⏳ Uses legacy `bedrockrs_proto::v786` in geyserite-core
- ✅ Migrated to `bedrock-protocol-rs` or not used yet
- 🔄 In progress
- ⏸️ Blocked - Migration blocked by GamePackets enum architecture

| Packet | Status | Migration | Notes |
|--------|--------|-----------|-------|
| AddEntityPacket | 🟣 Agent-E | ⏳ | Entity spawning - AddActorPacket in legacy |
| AddItemEntityPacket | 🟣 Agent-E | ⏳ | Item entity - AddItemActorPacket in legacy |
| AddPaintingPacket | ✅ Done | ✅ | Painting spawning (Agent-B) |
| AddPlayerPacket | 🟣 Agent-E | ✅ | Player spawning |
| AddVolumeEntityPacket | ✅ Done | ✅ | Volume entity (Agent-B) |
| AdventureSettingsPacket | ✅ Done | ✅ | Settings packet (Agent-D) |
| AgentAnimationPacket | ✅ Done | ✅ | Education Edition agent animations |
| AnimatePacket | ✅ Done | 🔄 Translate-C | Uses legacy for BedrockAction |
| AvailableCommandsPacket | ✅ Done | ⏸️ Blocked | Complex command data - blocked by GamePackets enum |
| AvailableEntityIdentifiersPacket | ✅ Done | ✅ | Entity type registry NBT (Agent-E) |
| BiomeDefinitionListPacket | ✅ Done | ✅ | NBT pre-v800, binary v800+ (Agent-E) |
| BlockEntityDataPacket | ✅ Done | ⏸️ Blocked | BlockActorDataPacket in legacy - blocked by GamePackets enum |
| BossEventPacket | ✅ Done | ⏸️ Blocked | Boss bar (Agent-E) - blocked by GamePackets enum |
| CameraInstructionPacket | ✅ Done | ✅ | Camera control (v618-v859) |
| CameraPresetsPacket | ✅ Done | ✅ | Camera presets (v618-v818 versioned) |
| CameraShakePacket | ✅ Done | ✅ | Camera shake effect (Agent-D) |
| ChangeDimensionPacket | ✅ Done | 🔄 Agent-C | Uses legacy in respawn |
| ChunkRadiusUpdatedPacket | ✅ Done | 🔄 Agent-C | Uses legacy in player_position |
| ClientCheatAbilityPacket | ✅ Done | ✅ | Player abilities (v567-v594, deprecated) |
| ClientboundCloseFormPacket | ✅ Done | ✅ | Server-initiated form close |
| ClientboundDebugRendererPacket | ✅ Done | ✅ | Debug marker rendering (v428+) |
| CommandRequestPacket | ✅ Done | ⏸️ Blocked | Blocked by GamePackets enum |
| ContainerClosePacket | ✅ Done | 🔄 Translate-C | Blocked by GamePackets enum |
| ContainerOpenPacket | ✅ Done | 🔄 Translate-C | Blocked by GamePackets enum |
| ContainerRegistryCleanupPacket | ✅ Done | ✅ | Container cleanup (v729+) |
| CraftingDataPacket | ✅ Done | ⏸️ Blocked | Uses legacy in finish_configuration - blocked by GamePackets enum |
| CreativeContentPacket | ✅ Done | ✅ | Creative inventory (v407-v776 versioned) |
| DimensionDataPacket | ✅ Done | ✅ | Dimension definitions (v503+) |
| DisconnectPacket | ✅ Done | 🔄 Agent-B | Uses legacy for DisconnectMessage |
| EmoteListPacket | ✅ Done | ⏸️ Blocked | Uses legacy - blocked by GamePackets enum |
| EmotePacket | ✅ Done | ⏸️ Blocked | Uses legacy - blocked by GamePackets enum |
| EntityEventPacket | ✅ Done | ⏸️ Blocked | ActorEventPacket - uses legacy - blocked by GamePackets enum |
| EventPacket | 🟣 Agent-E | ✅ | Game events |
| FilterTextPacket | ✅ Done | ⏸️ Blocked | Uses legacy in session - blocked by GamePackets enum |
| GameRulesChangedPacket | ✅ Done | 🔄 Agent-C | Uses legacy |
| InventoryContentPacket | ✅ Done | ✅ | Inventory sync (Agent-C) |
| InventorySlotPacket | ✅ Done | ✅ | Slot updates (Agent-C) |
| InventoryTransactionPacket | ✅ Done | ✅ | Item interactions (Agent-C) |
| ItemComponentPacket | ✅ Done | ✅ | Custom component items (v419-v776 versioned) |
| ItemStackRequestPacket | ✅ Done | 🔄 Migration-2 | Uses legacy |
| ItemStackResponsePacket | ✅ Done | ✅ | Uses legacy |
| LecternUpdatePacket | ✅ Done | ✅ | Lectern updates (v340-v662) |
| LevelChunkPacket | 🟣 Agent-E | ⏳ | Uses legacy in chunk utils |
| LevelEventGenericPacket | ✅ Done | ✅ | Generic level events with NBT |
| LevelEventPacket | ✅ Done | 🔄 Translate-C | Uses legacy in many translators |
| LevelSoundEvent1Packet | ✅ Done | ✅ | Legacy sound events (deprecated v786) |
| LevelSoundEvent2Packet | ✅ Done | ✅ | Legacy sound events (deprecated v786) |
| LevelSoundEventPacket | ✅ Done | 🔄 Translate-C | Uses legacy |
| LoginPacket | 🟣 Agent-E | ✅ | High priority - Authentication |
| MobArmorEquipmentPacket | ✅ Done | ✅ | Armor equipment (v291-v712) |
| MobEffectPacket | ✅ Done | 🔄 Translate-C | Uses legacy |
| MobEquipmentPacket | ✅ Done | ✅ | Equipment held item |
| ModalFormRequestPacket | ✅ Done | ✅ | |
| ModalFormResponsePacket | ✅ Done | ✅ | |
| MoveEntityAbsolutePacket | ✅ Done | ✅ | MoveActorAbsolutePacket - uses legacy |
| MoveEntityDeltaPacket | ✅ Done | ✅ | MoveActorDeltaPacket - uses legacy |
| MovePlayerPacket | ✅ Done | 🔄 Agent-B | Uses legacy |
| MovementEffectPacket | ✅ Done | ✅ | Movement effects (Agent-B) |
| NetworkChunkPublisherUpdatePacket | ✅ Done | 🔄 Migration-4 | Uses legacy in chunk utils |
| NetworkStackLatencyPacket | ✅ Done | 🔄 Migration-4 | Uses legacy |
| OpenSignPacket | ✅ Done | 🔄 Migration-4 | Uses legacy in open_sign_editor |
| PhotoInfoRequestPacket | ✅ Done | ✅ | |
| PlaySoundPacket | ✅ Done | 🔄 Migration-4 | Uses legacy |
| PlayStatusPacket | ✅ Done | 🔄 Agent-B | Uses legacy in session |
| PlayerActionPacket | ✅ Done | 🔄 Migration-4 | Uses legacy in respawn |
| PlayerArmorDamagePacket | ✅ Done | ✅ | Armor damage (v407-v844) |
| PlayerAuthInputPacket | 🟣 Agent-E | ✅ | |
| PlayerFogPacket | ✅ Done | ✅ | Fog stack effects (v419+) |
| PlayerHotbarPacket | ✅ Done | 🔄 Migration-4 | Uses legacy in set_held_slot |
| PlayerListPacket | 🟣 Agent-E | ⏳ | Uses legacy |
| PlayerLocationPacket | ✅ Done | ✅ | Player location sharing (v800+) |
| PlayerSkinPacket | ✅ Done | ✅ | Player skin updates (Agent-E) |
| PlayerStartItemCooldownPacket | ✅ Done | ⏳ | Uses legacy in cooldown |
| PositionTrackingDBClientRequestPacket | ✅ Done | ⏳ | Uses legacy |
| RefreshEntitlementsPacket | ✅ Done | ✅ | Marketplace entitlements refresh |
| RemoveEntityPacket | ✅ Done | ⏳ | RemoveActorPacket - uses legacy |
| RemoveObjectivePacket | ✅ Done | ✅ | |
| RemoveVolumeEntityPacket | ✅ Done | ✅ | |
| RequestChunkRadiusPacket | ✅ Done | ⏳ | Uses legacy |
| RequestNetworkSettingsPacket | ✅ Done | ✅ | Network handshake (Agent-D) |
| ResourcePackDataInfoPacket | ✅ Done | ✅ | Resource pack transfer info |
| ResourcePacksInfoPacket | ✅ Done | ✅ | Resource pack list (v291-v818 versioned) |
| RespawnPacket | ✅ Done | 🔄 Agent-C | Uses legacy |
| ScriptCustomEventPacket | ✅ Done | ✅ | Custom script events (deprecated v594) |
| ServerPlayerPostMovePositionPacket | ✅ Done | ✅ | Player position sync (v630+) |
| ServerSettingsRequestPacket | ✅ Done | ⏳ | Uses legacy |
| ServerSettingsResponsePacket | ✅ Done | ⏳ | Uses legacy |
| ServerToClientHandshakePacket | ✅ Done | ✅ | Encryption handshake (Agent-D) |
| ServerboundPackSettingChangePacket | ✅ Done | ✅ | Resource pack settings (v844+) |
| SetActorDataPacket | ✅ Done | ⏳ | Uses legacy in set_entity_data |
| SetActorLinkPacket | ✅ Done | ⏳ | Uses legacy in set_passengers |
| SetActorMotionPacket | ✅ Done | ⏳ | Uses legacy |
| SetCommandsEnabledPacket | ✅ Done | ✅ | |
| SetDefaultGameTypePacket | ✅ Done | ⏳ | Uses legacy |
| SetDifficultyPacket | ✅ Done | 🔄 Agent-C | Uses legacy |
| SetDisplayObjectivePacket | ✅ Done | ⏳ | Uses legacy in scoreboard |
| SetEntityDataPacket | 🟣 Agent-E | ⏳ | Entity metadata - SetActorDataPacket |
| SetEntityLinkPacket | ✅ Done | ⏳ | Uses legacy in set_entity_link |
| SetEntityMotionPacket | ✅ Done | ⏳ | SetActorMotionPacket - uses legacy |
| SetHudPacket | ✅ Done | ✅ | HUD visibility (Agent-D) |
| SetPlayerGameTypePacket | ✅ Done | ⏳ | Uses legacy |
| SetPlayerInventoryOptionsPacket | ✅ Done | ⏳ | Uses legacy |
| SetScorePacket | ✅ Done | ⏳ | Uses legacy in scoreboard |
| SetSpawnPositionPacket | ✅ Done | ⏳ | Uses legacy |
| SetTimePacket | ✅ Done | 🔄 Agent-C | Uses legacy |
| SetTitlePacket | ✅ Done | 🔄 Agent-B | Uses legacy |
| ShowCreditsPacket | ✅ Done | 🔄 Agent-C | Uses legacy |
| ShowStoreOfferPacket | ✅ Done | ✅ | Store offer display (Agent-B) |
| SpawnExperienceOrbPacket | ✅ Done | ⏳ | Uses legacy in add_entity |
| SpawnParticleEffectPacket | ✅ Done | ⏳ | Uses legacy in level_particles |
| StartGamePacket | ✅ Done | ✅ | HIGH priority - Game init (Agent-C) |
| StopSoundPacket | ✅ Done | 🔄 Agent-C | Uses legacy |
| StructureDataResponsePacket | ✅ Done | ⏳ | Uses legacy in block_entity_data |
| SubChunkPacket | ✅ Done | ✅ | Sub chunk data (v471+) |
| SubChunkRequestPacket | ✅ Done | ✅ | Sub chunk data request (v471+) |
| SyncEntityPropertyPacket | ✅ Done | ✅ | Entity property sync (Agent-B) |
| TakeItemActorPacket | ✅ Done | ⏳ | Uses legacy in take_item_entity |
| TextPacket | ✅ Done | 🔄 Agent-B | Uses legacy |
| ToastRequestPacket | ✅ Done | ⏳ | Uses legacy in update_advancements |
| ToggleCrafterSlotRequestPacket | ✅ Done | ✅ | Crafter slot toggle (v630+) |
| TransferPacket | ✅ Done | ⏳ | TransferPlayerPacket - uses legacy |
| TrimDataPacket | ✅ Done | ⏳ | Uses legacy in update_recipes |
| UnknownPacket | ✅ Done | ✅ | Wrapper for unknown packet types |
| UnlockedRecipesPacket | ✅ Done | ⏳ | Uses legacy |
| UpdateAbilitiesPacket | ✅ Done | ⏳ | Uses legacy in session |
| UpdateAdventureSettingsPacket | ✅ Done | ⏳ | Uses legacy in session |
| UpdateAttributesPacket | ✅ Done | ⏳ | Uses legacy |
| UpdateBlockPacket | ✅ Done | ⏳ | Uses legacy in chunk utils |
| UpdateClientInputLocksPacket | ✅ Done | ✅ | Client input locking |
| UpdateSoftEnumPacket | ✅ Done | ✅ | Dynamic enum updates for commands |
| UpdateTradePacket | ✅ Done | ⏳ | Uses legacy in merchant_offers |

## Porting Strategy

### Step 1: Find the packet definition
```bash
cat ../cloudburst-protocol-eval/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/{PacketName}.java
```

### Step 2: Find all serializer versions
```bash
find ../cloudburst-protocol-eval -name "{PacketName}Serializer*.java" | sort
```

### Step 3: Choose the tier
- **Tier 1 (derive macro):** Simple fields with `#[since]`/`#[until]` only
- **Tier 2 (manual VersionedPacket):** Conditional serialization based on field values
- **Tier 3 (serializer_override):** Complete wire format restructure in some version

### Step 4: Port the packet
1. Create `src/packet/{packet_name}.rs`
2. Add packet struct with appropriate derives/attributes
3. Register in `src/codec/v291/mod.rs`
4. Add tests

## Priority Order (by Geyser usage frequency)

High priority (core functionality):
1. StartGamePacket - Game initialization
2. LoginPacket - Authentication
3. PlayStatusPacket - Connection status
4. DisconnectPacket - Disconnection
5. TextPacket ✅ - Chat messages
6. MovePlayerPacket - Player movement
7. AddPlayerPacket - Player spawning
8. AddEntityPacket - Entity spawning
9. RemoveEntityPacket - Entity removal
10. SetEntityDataPacket - Entity metadata

Medium priority (gameplay):
11. InventoryContentPacket - Inventory sync
12. InventorySlotPacket - Slot updates
13. InventoryTransactionPacket - Item interactions
14. ContainerOpenPacket - Inventory opening
15. ContainerClosePacket - Inventory closing
16. PlayerListPacket - Tab list
17. LevelChunkPacket - World data
18. UpdateBlockPacket - Block changes
19. LevelEventPacket - World events
20. LevelSoundEventPacket - Sounds

Lower priority (can be deferred):
- Camera packets
- Scoreboard packets
- Form packets
- Resource pack packets
