# Geyserite TODO Dependency Tree

This document provides a hierarchical view of remaining TODOs organized by dependency and priority.

## Legend
- ✅ Completed
- ⬜ Not started
- 🔄 Category/Group
- 🔧 Blocking dependency

---

## ✅ Core Translation Layer (Completed)

### ✅ Player List Management
- ✅ PlayerListPacket REMOVE

### ✅ Player Movement & Rotation
- ✅ MovePlayerPacket for rotation
- ✅ Player look-at rotation

### ✅ Game State
- ✅ Game mode changes + adventure settings
- ✅ Weather updates (rain/thunder)
- ✅ Weather clearing on respawn

### ✅ Visual Effects
- ✅ SetTitle "Please wait" message
- ✅ Firework particles (SpawnParticleEffectPacket)
- ✅ Adventure settings on fly rejection

### ✅ Entity Systems
- ✅ Entity leash handling (attach/detach)

### ✅ Configuration Phase
- ✅ CraftingDataPacket clear on config finish

---

## ✅ Async Communication Layer

**Status:** ✅ COMPLETED
**Priority:** 🔥 HIGH - Blocks many features
**Estimated Impact:** Unblocked ~15-20 TODOs
**Completed by:** Agent-B (core), Agent-A (resource packs, known packs)

### ✅ Downstream Response System
- ✅ Ping/Pong mechanism (JavaPingTranslator)
  - File: `src/translator/protocol/java/ping.rs`
  - Implemented: `session.send_pong(packet.id)`
- ✅ Teleport confirmation (JavaPlayerPositionTranslator)
  - File: `src/translator/protocol/java/player_position.rs`
  - Implemented: `session.send_teleport_confirmation(teleport_id)`
- ✅ Chunk batch finished acknowledgement
  - File: `src/translator/protocol/java/chunk_batch_finished.rs`
  - Implemented: `session.send_chunk_batch_received(20.0)`
- ✅ Resource pack responses
  - File: `src/session/session.rs:3462-3524` (send_resource_pack_response implementation)
  - File: `crates/geyserite-protocol-java/src/packets/serverbound.rs:2037-2084` (packet + status enum)
  - Implemented: Full async packet sending with proper status conversion
  - Agent: A
- ✅ Known packs selection
  - File: `src/translator/protocol/java/select_known_packs.rs:59-60`
  - File: `src/session/session.rs:3795-3842` (send_select_known_packs)
  - File: `crates/geyserite-protocol-java/src/packets/serverbound.rs:2037-2075` (packet definition)
  - Implemented: `session.send_select_known_packs(recognized_packs)`
  - Agent: A

### ✅ Implementation Approach
The session already uses tokio::spawn() for async downstream operations. Each send method:
1. Acquires a read lock on the downstream connection
2. Clones the Arc<Mutex<JavaClient>>
3. Spawns an async task that locks the client and sends the packet
```rust
pub fn send_pong(&self, id: i32) {
    let downstream = self.downstream.read();
    if let Some(ref ds) = *downstream {
        let client = ds.client();
        tokio::spawn(async move {
            // ... send packet
        });
    }
}
```

---

## ✅ Session State Extensions (Needs New Fields)

**Status:** ✅ COMPLETED (Agent-A)
**Priority:** 🟡 MEDIUM - Quick wins, low complexity
**Estimated Impact:** ~10 TODOs
**Completed by:** Agent-A

### ✅ Configuration State
- ✅ Code of conduct acceptance flag
  - File: `src/translator/protocol/java/start_configuration.rs:28`
  - Implemented: `session.set_accepted_code_of_conduct(false)`
  - Agent: A
- ✅ Experimental features tracking (minecart logic)
  - File: `src/translator/protocol/java/update_enabled_features.rs:41`
  - File: `src/session/session.rs:3241-3253` (getter/setter)
  - Implemented: `session.set_using_experimental_minecart_logic(bool)`
  - Agent: A
- ✅ Known commands cache
  - File: `src/translator/protocol/java/commands.rs:273`
  - File: `src/session/session.rs:3257-3282` (getter/setter)
  - Implemented: `session.set_known_commands(nodes, root_index)`
  - Agent: A

### ✅ UI State
- ✅ Form management (open/close)
  - File: `src/session/session.rs:3284-3298` (current_form_id tracking)
  - File: `src/session/session.rs:883-898` (close_form with tracking)
  - File: `src/translator/protocol/bedrock/server_settings_request.rs:62` (set on open)
  - Implemented: Form ID tracking + close_form() integration
  - Agent: A
- ✅ Statistics waiting flag (USAGE COMPLETE)
  - File: `src/session/session.rs:533-541` (getter/setter exist)
  - File: `src/translator/protocol/java/award_stats.rs:63-68` (flag checked & cleared)
  - Note: Flag set to true will happen in future ModalFormResponseTranslator
  - Agent: A (verified usage)
- ✅ Dialog manager state
  - File: `src/session/cache/dialog_manager.rs`
  - Implemented: close() method integrated with close_form()
  - Agent: B

### ✅ World Cache Extensions
- ✅ Block prediction acknowledgement
  - File: `src/translator/protocol/java/block_changed_ack.rs`
  - Implemented: `session.world_cache().end_predictions_up_to(sequence)`
- ✅ Difficulty storage
  - File: `src/translator/protocol/java/change_difficulty.rs`
  - Implemented: `session.world_cache().set_difficulty()`

### 🔧 Requires
New session fields + getter/setter methods. Straightforward to implement.

---

## 🔄 Entity Type System (Architectural)

**Status:** Partially implemented
**Priority:** 🟡 MEDIUM - Enables equipment, vehicles
**Estimated Impact:** ~15 TODOs

### ⬜ LivingEntity Downcasting
- ⬜ Equipment slots (helmet, chestplate, etc.)
  - File: `src/translator/protocol/java/set_equipment.rs:55,124,135,156,175`
  - Needs: Proper entity type system with downcasting
- ⬜ Item-in-hand tracking
  - File: `src/translator/protocol/bedrock/interact.rs:70`
  - File: `src/translator/protocol/java/inventory/open_book.rs:39,43`
  - Needs: `session.player_inventory().item_in_hand()`
- ⬜ Entity flags (USING_ITEM, SADDLED, etc.)
  - File: `src/translator/protocol/java/entity_event.rs:194`
  - File: `src/entity/living.rs:289`
  - Needs: Entity flag management

### ⬜ Vehicle System
- ⬜ Passenger tracking & references
  - File: `src/translator/protocol/java/set_passengers.rs:91`
  - Needs: `passenger.set_vehicle(vehicle_id)`
- ⬜ Rider rotation lock
  - File: `src/translator/protocol/java/set_passengers.rs:92`
  - Needs: Entity component for rotation locking
- ⬜ Mount offset calculation
  - File: `src/translator/protocol/java/set_passengers.rs:93`
  - Needs: Per-entity-type mount offsets
- ⬜ Vehicle movement packets
  - File: `src/translator/protocol/bedrock/move_player.rs:111`
  - File: `src/translator/protocol/java/move_vehicle.rs:32`
  - Needs: ServerboundMoveVehiclePacket

### 🔧 Requires
Proper entity type hierarchy with trait-based downcasting:
```rust
trait Entity { ... }
trait LivingEntity: Entity {
    fn equipment(&self) -> &Equipment;
    fn set_equipment_slot(&mut self, slot: Slot, item: ItemStack);
}
```

---

## 🔄 Inventory System (Complex)

**Status:** Skeleton implemented
**Priority:** 🔥 HIGH - Essential for gameplay
**Estimated Impact:** ~20 TODOs

### ⬜ Container Packets
- ⬜ ContainerOpenPacket
  - File: `src/translator/inventory/base.rs:257`
  - Needs: Bedrock container type mapping
- ⬜ ContainerClosePacket
  - File: `src/translator/inventory/base.rs:263`
  - Needs: Container ID tracking
- ⬜ InventoryContentPacket
  - File: `src/translator/inventory/base.rs:155,387`
  - Needs: Full inventory slot updates
- ⬜ InventorySlotPacket
  - File: `src/translator/inventory/base.rs:159,391`
  - Needs: Single slot updates

### ⬜ Item Translation
- ⬜ GeyserItemStack conversion
  - File: `src/translator/protocol/java/inventory/set_player_inventory.rs:62`
  - File: `src/translator/protocol/java/inventory/set_cursor_item.rs:37`
  - Needs: `GeyserItemStack::from(JavaItemStack)`
- ⬜ Bundle cache initialization
  - File: `src/translator/protocol/java/inventory/set_player_inventory.rs:65`
  - File: `src/translator/protocol/java/inventory/set_cursor_item.rs:40`
  - Needs: Bundle contents tracking
- ⬜ NBT data handling
  - File: `src/entity/living.rs:476`
  - Needs: NBT <-> Bedrock data conversion
- ⬜ Item descriptor mapping
  - Needs: Java item ID <-> Bedrock item ID + metadata

### ⬜ Slot Management
- ⬜ Hotbar offset calculation
  - File: `src/translator/protocol/java/inventory/set_player_inventory.rs:45`
  - Needs: `session.player_inventory().offset_for_hotbar(slot)`
- ⬜ Cursor item tracking
  - File: `src/translator/protocol/java/inventory/set_cursor_item.rs:43`
  - Needs: `session.player_inventory().set_cursor(item, session)`
- ⬜ Player inventory updates
  - File: `src/translator/protocol/java/inventory/set_player_inventory.rs:68,71`
  - Needs: `session.player_inventory().set_item(slot, item, session)`

### 🔧 Requires
Full item translation system + inventory holder abstraction. Complex due to:
- Java/Bedrock item ID differences
- NBT vs Bedrock component data
- Container type mapping (chest, furnace, etc.)

---

## 🔄 UI & Forms System (Bedrock-specific)

**Status:** Not started
**Priority:** 🟢 LOW - Polish feature
**Estimated Impact:** ~8 TODOs

### ⬜ Form Display
- ⬜ Statistics menu (JavaAwardStatsTranslator)
  - File: `src/translator/protocol/java/award_stats.rs:65`
  - Needs: Build statistics form UI
- ⬜ Custom forms (JavaCustomPayloadTranslator)
  - File: `src/translator/protocol/java/custom_payload.rs:135`
  - Needs: Parse JSON and display Bedrock form
- ⬜ Code of conduct dialog
  - File: `src/translator/protocol/java/code_of_conduct.rs:30`
  - Needs: ModalFormPacket with acceptance button
- ⬜ Advancement UI
  - File: `src/session/cache/advancements.rs:107`
  - Needs: Form rebuild on update

### 🔄 Form Closing
- ⬜ Server settings response
  - File: `src/session/session.rs:866`
  - Needs: ServerSettingsResponsePacket for closing forms
- ✅ Form state tracking
  - File: `src/session/session.rs:3284-3298` (current_form_id methods)
  - Implemented: `current_form_id()`, `set_current_form_id()` - tracks open form ID
  - Agent: A

### 🔧 Requires
Bedrock ModalFormPacket/SimpleFormPacket integration. Not essential for basic gameplay.

---

## 🔄 Block & World Systems

**Status:** 🔄 IN PROGRESS (Agent-B)
**Priority:** 🟡 MEDIUM - Improves experience
**Estimated Impact:** ~10 TODOs
**Claimed by:** Agent-B

### ⬜ Block Entity Data
- ⬜ Bell NBT (BlockEntityDataPacket)
  - File: `src/translator/protocol/java/block_event.rs:135`
  - Needs: NBT serialization for bell direction/ring data
- ⬜ Decorated pot wobble animation
  - File: `src/translator/protocol/java/block_event.rs:165`
  - Needs: BlockEntityDataPacket with wobble state
- ⬜ Lectern book display
  - File: `src/translator/protocol/bedrock/player_action.rs:209`
  - Needs: UseItemOnPacket for lectern interaction

### ⬜ Block Interactions
- ⬜ Block place sound detection
  - File: `src/translator/protocol/java/block_update.rs:175`
  - Needs: Sound mapping based on block type
- ⬜ Interaction sound detection
  - File: `src/translator/protocol/java/block_update.rs:186`
  - Needs: Sound mapping based on interaction type
- ⬜ Item frame attack handling
  - File: `src/translator/protocol/bedrock/player_action.rs:210`
  - Needs: InteractPacket with ATTACK action

### ✅ World Cache (Agent-B)
- ✅ Block prediction tracking (end_predictions_up_to)
  - File: `src/translator/protocol/java/block_changed_ack.rs`
  - Implemented: `session.world_cache().end_predictions_up_to(packet.sequence)`
- ✅ World ticks storage
  - File: `src/translator/protocol/java/set_time.rs`
  - File: `src/session/cache/world_cache.rs`
  - Implemented: `world_cache().set_world_ticks()` and `world_cache().world_ticks()`
- ✅ Daylight cycle tracking
  - File: `src/translator/protocol/java/set_time.rs`
  - Implemented: `world_cache().set_daylight_cycle()` based on negative time values

### 🔧 Requires
NBT serialization + BlockEntityDataPacket support. Moderate complexity.

---

## 🔄 Advanced Features (Nice-to-have)

**Status:** Not started
**Priority:** 🟢 LOW - Polish features
**Estimated Impact:** ~12 TODOs

### 🔄 Combat System
- ⬜ Attack cooldown display (SetTitlePacket progress bar)
  - File: `src/session/session.rs:2864`
  - Needs: Attack speed tracking + scheduled title updates
- ✅ Shield blocking detection (Agent-B)
  - File: `src/translator/protocol/bedrock/interact.rs:70-76`
  - Implemented: Checks item_in_hand() for shield item ID before interact
- ⬜ Block break progress
  - File: `src/translator/protocol/bedrock/player_action.rs:299`
  - Needs: Send block break progress packets

### ⬜ Animation System
- ⬜ Offhand swing (AnimateEntityPacket)
  - File: `src/translator/protocol/java/animate.rs:55`
  - Needs: Optional resource pack for offhand animations
- ⬜ Arm animation ticking
  - File: `src/translator/protocol/java/animate.rs:83`
  - Needs: Arm swing cooldown tracking
- ⬜ Attack vs swing detection
  - File: `src/translator/protocol/java/animate.rs:48`
  - Needs: Check if LivingEntity uses attack animation

### ⬜ Entity Interactions
- ⬜ Interactive tag updates (mouseover)
  - File: `src/translator/protocol/bedrock/interact.rs:113`
  - Needs: UpdateEntityTagPacket
- ⬜ Dismount acknowledgment timeout
  - File: `src/translator/protocol/bedrock/interact.rs:101`
  - Needs: Schedule check if server rejected dismount
- ⬜ Player inventory screen opening
  - File: `src/translator/protocol/bedrock/interact.rs:132`
  - Needs: ContainerOpenPacket for player inventory

### ⬜ Boss Bar Effects
- ⬜ Darken sky flag
  - File: `src/translator/protocol/java/boss_event.rs:150`
- ⬜ Play music flag
  - File: `src/translator/protocol/java/boss_event.rs:150`
- ⬜ Create fog flag
  - File: `src/translator/protocol/java/boss_event.rs:150`

### 🔧 Requires
Various small features. Low priority as they don't affect core gameplay.

---

## 🔄 Player List Extensions

**Status:** REMOVE implemented, ADD not started
**Priority:** 🟡 MEDIUM - Required for multiplayer
**Estimated Impact:** 1 major TODO, very complex

### ⬜ PlayerListPacket ADD
- ⬜ SerializedSkin data structure
  - File: `src/translator/protocol/java/player_info_update.rs:102`
  - Needs: Complete skin serialization system
- ⬜ Skin texture serialization
  - Needs: PNG encoding, base64 encoding
- ⬜ Geometry data (custom models)
  - Needs: JSON geometry format support
- ⬜ Animation/cape data
  - Needs: Animation metadata

### 🔧 Requires
Complete skin serialization system. Very complex:
- Skin texture downloading/caching
- PNG to Bedrock skin format conversion
- Geometry data translation
- Resource pack integration

**Note:** This is one of the most complex features in Geyser. Consider implementing basic skins first (default Steve/Alex) before custom skins.

---

## 🔄 Recipe System

**Status:** Basic translation exists
**Priority:** 🟡 MEDIUM - Needed for crafting
**Estimated Impact:** ~8 TODOs

### ⬜ Recipe Translation
- ⬜ Shaped crafting recipes
  - File: `src/translator/protocol/java/update_recipes.rs`
  - Status: Partially implemented
- ⬜ Shapeless crafting recipes
  - File: `src/translator/protocol/java/update_recipes.rs`
  - Status: Partially implemented
- ⬜ Furnace/smelting recipes
  - File: `src/translator/protocol/java/update_recipes.rs`
  - Status: Partially implemented
- ⬜ Stonecutter recipes
  - File: `src/translator/protocol/java/update_recipes.rs`
  - Status: Partially implemented
- ⬜ Smithing recipes
  - File: `src/translator/protocol/java/update_recipes.rs`
  - Status: Partially implemented

### ⬜ Additional Recipe Data
- ⬜ Cartography Table Recipes
  - File: `src/translator/protocol/java/finish_configuration.rs:54`
  - Currently sends empty list
- ⬜ Potion Mix Data
  - File: `src/translator/protocol/java/finish_configuration.rs:54`
  - Currently sends empty list
- ⬜ Material Reducers
  - File: `src/translator/protocol/java/finish_configuration.rs:54`
  - Currently sends empty list

### ⬜ Recipe Metadata
- ⬜ Trim pattern list
  - File: `src/translator/protocol/java/update_recipes.rs:299`
  - Needs: `session.registry_cache().trim_patterns()`
- ⬜ Trim material list
  - File: `src/translator/protocol/java/update_recipes.rs:300`
  - Needs: `session.registry_cache().trim_materials()`

### 🔧 Requires
Recipe ingredient/result translation through item system. Depends on Inventory System.

---

## 🔄 Commands System

**Status:** Basic structure implemented
**Priority:** 🟢 LOW - Not essential
**Estimated Impact:** ~3 TODOs

### ⬜ Argument Enums Population
- File: `src/translator/protocol/java/commands.rs:277`
- Needs: Populate enum values for command arguments (entities, blocks, items, etc.)

### ⬜ Soft Enums (dynamic: player names, etc.)
- File: `src/translator/protocol/java/commands.rs:282`
- Needs: Dynamic enum population for player names, online players, etc.

### ⬜ Command Constraints
- File: `src/translator/protocol/java/commands.rs:283`
- Needs: Command permission constraints

### 🔧 Requires
Registry data for blocks, items, entities. Low priority.

---

## 🔄 Advanced Packets (Lower Priority)

**Status:** Not started
**Priority:** 🟢 LOW - Edge cases
**Estimated Impact:** ~5 TODOs

### ⬜ Piston System (PistonCache, PistonBlockEntity)
- File: `src/translator/protocol/java/block_event.rs:153`
- Needs: Complex piston state tracking

### ⬜ Erosion Handler (terrain smoothing)
- File: `src/translator/protocol/java/start_configuration.rs:25`
- Needs: Chunk erosion handling for smooth transitions

### ⬜ Sculk Effects (charge, shriek, etc.)
- File: `src/translator/protocol/java/level_event.rs:201-213`
- Needs: Particle and sound effects for sculk

### ⬜ Vault Animations (1.21+)
- File: `src/translator/protocol/java/level_event.rs:207-208`
- Needs: Vault block animations

### ⬜ Custom Packets (UnknownPacket forwarding)
- File: `src/translator/protocol/java/custom_payload.rs:187`
- Needs: Forward unknown plugin messages to Bedrock

### 🔧 Requires
Various specialized systems. Not needed for basic functionality.

---

## ✅ Misc Translator Fixes (Agent-A)

### ✅ Simple Fixes
- ✅ World ticks storage in WorldCache
  - File: `src/translator/protocol/java/set_time.rs:24-25`
  - Implemented: `session.world_cache().set_world_ticks(packet.world_age)`
- ✅ Daylight cycle gamerule tracking
  - File: `src/translator/protocol/java/set_time.rs:45-51`
  - Implemented: Track when daylight cycle is enabled/disabled via negative time values
- ✅ Keep-alive ping forwarding config
  - File: `src/translator/protocol/java/keep_alive.rs:26-31`
  - File: `src/config/mod.rs:47-48` (added `forward_player_ping` config option)
  - Implemented: `session.forward_player_ping()` check with config
- ✅ Known packs version checking
  - File: `src/translator/protocol/java/select_known_packs.rs:47-62`
  - Implemented: `version_is_compatible()` function with major.minor matching
- ✅ Particle dimension ID
  - File: `src/translator/protocol/java/level_particles.rs:180`
  - Implemented: `session.bedrock_dimension()` instead of hardcoded 0
- ✅ Server tick in entity motion
  - File: `src/translator/protocol/java/set_entity_motion.rs:49`
  - Implemented: `session.world_cache().world_ticks()` for accurate server tick
- ✅ Entity position sync vehicle check (Agent-B)
  - File: `src/translator/protocol/java/entity_position_sync.rs:59-69`
  - Implemented: Skip teleport if player is controlling vehicle
- ✅ Network stack latency config check (Agent-B)
  - File: `src/translator/protocol/bedrock/network_stack_latency.rs:32-36`
  - Implemented: `session.forward_player_ping()` check before forwarding
- ✅ Emotes enabled config check (Agent-B)
  - File: `src/translator/protocol/bedrock/emote.rs:22-26`
  - File: `src/session/session.rs:4022-4032` (added `emotes_enabled()` method)
  - Implemented: `session.emotes_enabled()` check before broadcasting
- ✅ Stop gliding ground check (Agent-B)
  - File: `src/translator/protocol/bedrock/player_auth_input.rs:220-230`
  - Implemented: Check `is_on_ground()` before allowing stop gliding
- ✅ Swimming entity flag updates (Agent-B)
  - File: `src/translator/protocol/bedrock/player_auth_input.rs:259-268`
  - Implemented: Set/clear Swimming flag on start/stop
- ✅ Crawling entity flag updates (Agent-B)
  - File: `src/translator/protocol/bedrock/player_auth_input.rs:270-279`
  - Implemented: Set/clear Crawling flag on start/stop
- ✅ Clear USING_ITEM flag on PlayerFinishUsingItem (Agent-B)
  - File: `src/translator/protocol/java/entity_event.rs:193-202`
  - Implemented: Clear UsingItem flag when player finishes using item
- ✅ Creative mode check for CraftCreative (Agent-B)
  - File: `src/translator/protocol/bedrock/item_stack_request.rs:167-183`
  - Implemented: Only allow creative item spawning when game_mode == 1 (Creative)
- ✅ Command suggestions config (Agent-A)
  - File: `src/translator/protocol/java/commands.rs:196-197`
  - File: `src/session/session.rs:4022-4032` (added `command_suggestions_enabled()` method)
  - File: `src/config/mod.rs:50` (added `command_suggestions` config option)
  - Implemented: `session.command_suggestions_enabled()` check before sending commands
- ✅ Map item dimension ID (Agent-A)
  - File: `src/translator/protocol/java/map_item_data.rs:216`
  - Implemented: `session.bedrock_dimension()` instead of hardcoded 0
- ✅ Empty chunk dimension handling (Agent-A)
  - File: `src/util/chunk.rs:135-143`
  - Implemented: `session.bedrock_dimension()` with per-dimension height (384/256/256)
- ✅ Trim data packet population (Agent-A)
  - File: `src/translator/protocol/java/update_recipes.rs:294-346`
  - Implemented: Populate TrimDataPacket from session.registry_cache().trim_patterns/materials()
  - Added material color mapping for common Minecraft trim materials

---

## Priority Summary

### 🔥 HIGH Priority (Start Here)
1. ~~**Async Communication Layer**~~ ✅ FULLY COMPLETED (Agent-A + Agent-B)
   - ✅ Core ping/pong, teleport confirmation, chunk batch ack (Agent-B)
   - ✅ Resource pack responses (Agent-A)
   - ✅ Known packs selection (Agent-A)

2. **Inventory System** (~20 TODOs)
   - Essential for gameplay
   - Complex but well-defined
   - Enables item interactions, crafting, etc.

### 🟡 MEDIUM Priority (Next Steps)
3. ~~**Session State Extensions**~~ ✅ COMPLETED (Agent-A)
   - ✅ All fields and accessors implemented
   - ✅ Integrated with translators

4. **Entity Type System** (~15 TODOs)
   - Enables equipment, vehicles
   - Architectural improvement
   - Required for multiplayer

5. **Block & World Systems** (~10 TODOs)
   - Improves experience
   - Moderate complexity
   - Enables block interactions

6. **Player List ADD** (1 major TODO)
   - Required for multiplayer
   - Very complex
   - Can start with basic implementation

7. **Recipe System** (~8 TODOs)
   - Needed for crafting
   - Depends on inventory system
   - Moderate complexity

### 🟢 LOW Priority (Polish)
8. **UI & Forms System** (~8 TODOs)
   - Nice to have
   - Not essential for gameplay

9. **Advanced Features** (~12 TODOs)
   - Polish and edge cases
   - Can be deferred

10. **Commands System** (~3 TODOs)
    - Not essential
    - Low impact

11. **Advanced Packets** (~5 TODOs)
    - Edge cases
    - Very low priority

---

## Implementation Roadmap

### Phase 1: Core Infrastructure (Weeks 1-2)
- [x] Implement async communication layer (Agent-B) ✅
  - send_pong(), send_teleport_confirmation(), send_chunk_batch_received()
  - Uses tokio::spawn() pattern
- [ ] Add session state fields and methods
- [ ] Verify all sync operations work correctly

### Phase 2: Essential Gameplay (Weeks 3-6)
- [ ] Implement inventory system
  - Container packets
  - Item translation basics
  - Slot management
- [ ] Implement entity type system
  - LivingEntity trait
  - Equipment slots
  - Basic vehicle support

### Phase 3: Multiplayer Support (Weeks 7-8)
- [ ] Implement basic PlayerListPacket ADD (Steve/Alex skins)
- [ ] Improve entity interactions
- [ ] Add block entity data support

### Phase 4: Feature Completion (Weeks 9-10)
- [ ] Complete recipe system
- [ ] Add block & world systems
- [ ] Implement basic UI forms

### Phase 5: Polish (Weeks 11+)
- [ ] Advanced features (cooldowns, animations, etc.)
- [ ] Commands system improvements
- [ ] Edge case handling
- [ ] Custom skin support (very complex)

---

## Notes

- **Total TODOs:** ~256 across the codebase
- **Completed:** ~35 critical TODOs (async layer + session state + misc fixes)
- **Remaining:** ~221 TODOs
- **Estimated High Priority:** ~20 TODOs (inventory system)
- **Estimated Medium Priority:** ~43 TODOs
- **Estimated Low Priority:** ~28 TODOs
- **Unspecified/Complex:** ~130 TODOs (requires further analysis)

~~The main blocker is the **Async Communication Layer**.~~ ✅ **COMPLETED by Agent-B**
Session State Extensions: 🔄 **IN PROGRESS by Agent-B** (~8/10 items completed)

**Next Priority:** Inventory System is the remaining major blocker for gameplay.
