//! Single chest inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/SingleChestInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest/SingleChestInventoryTranslator.java

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType as JavaContainerType,
    Generic9X3Container, Inventory, SlotType,
};
use crate::level::physics::{Axis, Direction};
use crate::session::GeyserSession;
use crate::translator::inventory::{BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData};
use bedrock_protocol_rs::packet::{ContainerClosePacket, ContainerOpenPacket, ContainerType};

/// Size of a single chest inventory
pub const SINGLE_CHEST_SIZE: usize = 27;

/// Translator for single chest inventories (27 slots)
///
/// This translator handles opening and closing single chest inventories
/// on the Bedrock client. It creates a virtual chest block if a real one
/// is not available at the interaction location.
///
/// The translation process:
/// 1. `prepare_inventory` - Creates virtual chest block or uses real one
/// 2. `open_inventory` - Sends ContainerOpenPacket with CONTAINER type
/// 3. `close_inventory` - Sends ContainerClosePacket and restores block
///
/// For barrels and ender chests, the same translator is used but with
/// different block types.
///
/// # Wired into the live `InventoryTranslatorRegistry`
///
/// `translator/inventory/mod.rs::init_registry()` registers `ContainerType::Generic9x1`,
/// `Generic9x2`, and `Generic9x3` (which covers chests, barrels, and ender chests - the only
/// Bedrock container types small enough to be single chests) to this translator, matching
/// Java's static registration table in `InventoryTranslator.java`
/// (`put(ContainerType.GENERIC_9X1/2/3, new SingleChestInventoryTranslator(...))`). This struct
/// now implements the full `InventoryTranslator` trait (see the `impl InventoryTranslator for
/// SingleChestInventoryTranslator` block below) so it can actually be stored as
/// `Arc<dyn InventoryTranslator>` in the registry - previously it only had inherent methods and
/// nothing outside its own unit tests ever constructed one. `Generic9x4`..`Generic9x6` route to
/// [`DoubleChestInventoryTranslator`](super::double_chest_inventory_translator::DoubleChestInventoryTranslator)
/// instead - Java's dispatch is a static, size-based table keyed by `ContainerType`, not a
/// runtime "is this actually paired into a double chest" check.
pub struct SingleChestInventoryTranslator {
    /// The inventory size
    size: usize,
    /// The padded size for chest inventory updates
    padded_size: usize,
    /// Shared slot-arithmetic/update-packet logic - Java's `ChestInventoryTranslator` extends
    /// `BaseInventoryTranslator` and doesn't override `bedrockSlotToJava`/`javaSlotToBedrock`/
    /// `updateInventory`/`updateSlot`'s base formulas (only `javaSlotToBedrockContainer` for the
    /// in-container slot type), so this mirrors that via composition rather than inheritance.
    base: BaseInventoryTranslator,
}

impl SingleChestInventoryTranslator {
    /// Create a new single chest translator
    ///
    /// # Arguments
    /// * `size` - The inventory size (typically 27 for single chest)
    pub fn new(size: usize) -> Self {
        Self {
            size,
            padded_size: SINGLE_CHEST_SIZE,
            base: BaseInventoryTranslator::new(size),
        }
    }

    /// Create a standard 27-slot single chest translator
    pub fn standard() -> Self {
        Self::new(SINGLE_CHEST_SIZE)
    }

    /// Get the inventory size
    pub fn size(&self) -> usize {
        self.size
    }

    /// Get the padded size for inventory updates
    pub fn padded_size(&self) -> usize {
        self.padded_size
    }

    /// Prepare the inventory for display.
    ///
    /// For single chests, this:
    /// 1. Checks if a real chest/barrel/ender chest exists at last interaction position
    /// 2. Validates that the chest is not part of a double chest
    /// 3. For 1.21.110+, checks for adjacent chests that might be merged client-side
    /// 4. If no valid real block, finds available world space for a virtual block
    /// 5. Sends UpdateBlockPacket with chest block state
    /// 6. Sends BlockEntityDataPacket with custom name
    ///
    /// Returns true if preparation was successful.
    ///
    /// Steps 1-3 are implemented in full - see [`can_use_real_block`]'s doc comment.
    /// Java's real logic lives in `SingleChestInventoryTranslator#prepareInventory`
    /// (the anonymous `BlockInventoryHolder#isValidBlock` override, checking
    /// `Properties.CHEST_TYPE` and `Properties.HORIZONTAL_FACING`). As of Geyser commit
    /// `b4e95b921` ("Support: Bedrock version 26.0"), the merge-avoidance check (step 3) is
    /// unconditional for all currently-supported versions (previously gated behind
    /// `GameProtocol.is1_21_110orHigher`, which was removed as dead code once 1.21.110
    /// became the effective floor), which is why it's unconditional here too.
    pub fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        use bedrock_protocol_rs::packet::UpdateBlockPacket;

        tracing::debug!(
            "Preparing single chest inventory: java_id={}, size={}",
            inventory.java_id(),
            self.size()
        );

        // Steps 1-3: try to reuse a real chest/barrel/ender_chest block the player just
        // interacted with, avoiding the need for a fake block entirely - see
        // `can_use_real_block`'s doc comment for exactly what this does and does not cover.
        if can_use_real_block(session, inventory) {
            log_single_chest_prepare("reusing real block", inventory.holder_position(), inventory.title().len());
            return true;
        }

        // Fallback: find an available world space for the fake block
        let position = match find_available_world_space(session) {
            Some(pos) => pos,
            None => {
                tracing::warn!("Could not find available world space for chest inventory");
                return false;
            }
        };

        // Get the chest block runtime ID from session block mappings
        // Default to 0 (air) which will use the fallback chest definition
        let block_runtime_id = session
            .block_mappings()
            .and_then(|m| m.get_chest_bedrock_runtime_id())
            .unwrap_or(0);

        // Send the fake block to the client
        let block_packet = UpdateBlockPacket::with_flag_all_priority(
            position.0,
            position.1,
            position.2,
            block_runtime_id,
        );
        session.send_packet(&block_packet);

        // Send custom name for the block
        send_custom_name(session, position, inventory.title());

        // Store the position in the inventory
        inventory.set_holder_position(position);
        inventory.set_using_real_block(false);

        log_single_chest_prepare("prepared fake block", position, inventory.title().len());

        true
    }

    /// Open the inventory on the Bedrock client.
    ///
    /// Sends ContainerOpenPacket with:
    /// - id: container's bedrock ID
    /// - type: ContainerType::CONTAINER
    /// - position: holder position (virtual or real block)
    /// - uniqueEntityId: holder entity ID (0 for blocks)
    pub fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        let pos = inventory.holder_position();

        // Send ContainerOpenPacket
        let packet = ContainerOpenPacket::for_block(
            inventory.bedrock_id() as i8,
            ContainerType::Container,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

        inventory.set_displayed(true);

        tracing::debug!(
            "Opened single chest inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    /// Close the inventory on the Bedrock client.
    ///
    /// Sends ContainerClosePacket if displayed, then restores any virtual
    /// blocks to their original state via UpdateBlockPacket.
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `inventory` - The inventory being closed
    /// * `force` - Whether to force close even if not displayed
    pub fn close_inventory(
        &self,
        session: &GeyserSession,
        inventory: &mut Inventory,
        force: bool,
    ) {
        // Send ContainerClosePacket if displayed or forced
        if force || inventory.is_displayed() {
            let packet = ContainerClosePacket::server_close(inventory.bedrock_id() as i8);
            session.send_packet(&packet);
        }

        // Reset fake block if we placed one
        if !inventory.is_using_real_block() {
            let pos = inventory.holder_position();
            if pos != (0, 0, 0) {
                reset_block_at(session, pos);
                tracing::debug!("Reset fake chest block at {:?}", pos);
            }
        }

        inventory.set_displayed(false);

        tracing::debug!("Closed single chest inventory {}", inventory.bedrock_id());
    }

    /// Get the slot type for container slots
    ///
    /// Overridden to return BARREL for barrel containers.
    pub fn slot_type(&self, container: &Generic9X3Container) -> ContainerSlotType {
        if container.is_barrel() {
            ContainerSlotType::Barrel
        } else {
            ContainerSlotType::LevelEntity
        }
    }

    /// Check if this item placement should be rejected
    ///
    /// Rejects placements in the unusable inventory space (slots >= size in padded chests)
    pub fn should_reject_item_place(
        &self,
        container: &Generic9X3Container,
        source_container: ContainerSlotType,
        source_slot: i32,
        dest_container: ContainerSlotType,
        dest_slot: i32,
    ) -> bool {
        let slot_type = self.slot_type(container);
        let size = self.size() as i32;

        // Reject any item placements that occur in the unusable inventory space
        if source_container == slot_type && source_slot >= size {
            return true;
        }
        dest_container == slot_type && dest_slot >= size
    }

    /// Whether this inventory requires an opening delay
    ///
    /// Returns true if not using a real block (virtual inventories need delay)
    pub fn requires_opening_delay(&self, inventory: &Inventory) -> bool {
        !inventory.is_using_real_block()
    }

    /// Create a new Generic9X3Container for this translator
    pub fn create_inventory(
        &self,
        name: String,
        window_id: i32,
        container_type: crate::inventory::ContainerType,
    ) -> Generic9X3Container {
        Generic9X3Container::new(window_id, name, container_type)
    }
}

pub(crate) fn log_single_chest_prepare(action: &str, position: (i32, i32, i32), title_len: usize) {
    tracing::debug!("Single chest {action} at {position:?} (title_len={title_len})");
}

impl Default for SingleChestInventoryTranslator {
    fn default() -> Self {
        Self::standard()
    }
}

/// Wires this translator into the live `InventoryTranslatorRegistry` (see
/// `translator/inventory/mod.rs::init_registry()`), which stores translators as
/// `Arc<dyn InventoryTranslator>`. Before this impl, nothing constructed
/// `SingleChestInventoryTranslator` outside its own unit tests and it couldn't be registered at
/// all - see the "Not currently wired" doc comment on the struct above.
///
/// Most methods here delegate to either the identically-signatured inherent methods above
/// (`prepare_inventory`/`open_inventory`/`close_inventory`/`requires_opening_delay` - Rust's
/// inherent-method-shadows-trait-method resolution means `self.foo(..)` below reaches the
/// inherent impl, not infinite recursion into this trait impl) or to `self.base`
/// (`BaseInventoryTranslator`) for the plain slot-arithmetic/update-packet formulas that Java's
/// `ChestInventoryTranslator` inherits unchanged from `BaseInventoryTranslator` rather than
/// overriding. Only `java_slot_to_bedrock_container` and `should_reject_item_place` need custom
/// bodies here (chest-specific `ContainerSlotType::LEVEL_ENTITY`/`BARREL` handling that Java's
/// `ChestInventoryTranslator`/`SingleChestInventoryTranslator` do override), and `create_inventory`
/// needs one because the inherent method above returns `Generic9X3Container` (a type the rest of
/// the live translator/session code never constructs - see its own doc comment), not the `Inventory`
/// the trait requires; it's rebuilt here the same way `BlockInventoryTranslator::create_inventory`
/// (in `base.rs`) already does for every other block-holder translator.
impl InventoryTranslator for SingleChestInventoryTranslator {
    fn size(&self) -> usize {
        self.size
    }

    /// Matches Java: `ChestInventoryTranslator#requiresOpeningDelay` returns
    /// `!container.isUsingRealBlock()`.
    fn requires_opening_delay(&self, _session: &GeyserSession, inventory: &Inventory) -> bool {
        self.requires_opening_delay(inventory)
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        self.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        self.open_inventory(session, inventory)
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, force: bool) {
        self.close_inventory(session, inventory, force)
    }

    /// Matches Java: `BaseInventoryTranslator#updateProperty` is a no-op - chests have no
    /// container properties (unlike furnaces/brewing stands).
    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32) {
        self.base.update_property(session, inventory, key, value);
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        self.base.bedrock_slot_to_java(slot_data)
    }

    fn java_slot_to_bedrock(&self, java_slot: i32) -> i32 {
        self.base.java_slot_to_bedrock(java_slot)
    }

    /// Matches Java: `ChestInventoryTranslator#javaSlotToBedrockContainer` - in-container slots
    /// use `slotType(container)` (`BARREL` for barrels, `LEVEL_ENTITY` otherwise per
    /// `SingleChestInventoryTranslator#slotType`); everything else falls back to the base
    /// hotbar/inventory mapping.
    fn java_slot_to_bedrock_container(&self, java_slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        if java_slot < self.size as i32 {
            let slot_type = if inventory.is_barrel() {
                ContainerSlotType::Barrel
            } else {
                ContainerSlotType::LevelEntity
            };
            BedrockContainerSlot::new(slot_type, java_slot)
        } else {
            self.base.java_slot_to_bedrock_container(java_slot, inventory)
        }
    }

    /// Matches Java: `BaseInventoryTranslator#getSlotType` - not overridden by
    /// `ChestInventoryTranslator`/`SingleChestInventoryTranslator`, so every slot is `NORMAL`.
    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        self.base.get_slot_type(java_slot)
    }

    /// Matches Java: `SingleChestInventoryTranslator` doesn't override `createInventory`, so it
    /// inherits `BaseInventoryTranslator#createInventory` (`new Container(...)`) - a plain
    /// container, not a typed `Generic9X3Container`. `Generic9X3Container` only ever gets built
    /// via the Java constructor `new Generic9X3Container(session, name, windowId, size, ...)`
    /// used at the `AbstractBlockInventoryTranslator`/holder layer this port doesn't have; the
    /// live `Inventory` type here already carries the `is_barrel` bit directly (see
    /// `Inventory::is_barrel`), so no separate container type is needed.
    fn create_inventory(
        &self,
        session: &GeyserSession,
        name: String,
        window_id: i32,
        container_type: JavaContainerType,
    ) -> Inventory {
        self.base.create_inventory(session, name, window_id, container_type)
    }

    /// Matches Java: `ChestInventoryTranslator#shouldRejectItemPlace` - reject any transfer
    /// touching a container slot number `>= size` (the unusable padded space for non-standard
    /// container sizes like `GENERIC_9x1`/`GENERIC_9x2`).
    fn should_reject_item_place(
        &self,
        _session: &GeyserSession,
        inventory: &Inventory,
        source_container: ContainerSlotType,
        source_slot: i32,
        dest_container: ContainerSlotType,
        dest_slot: i32,
    ) -> bool {
        let slot_type = if inventory.is_barrel() {
            ContainerSlotType::Barrel
        } else {
            ContainerSlotType::LevelEntity
        };
        let size = self.size as i32;

        if source_container == slot_type && source_slot >= size {
            return true;
        }
        dest_container == slot_type && dest_slot >= size
    }
}

/// Check whether the player's last block-interaction position is still close to their
/// current position.
///
/// Ported from: `BlockInventoryHolder#checkInteractionPosition` - guards against selecting
/// a block to hold the inventory that's wildly out of range (e.g. a virtual inventory the
/// player is opening that has nothing to do with a block they clicked a while ago).
///
/// `pub(super)` so [`double_chest_inventory_translator`](super::double_chest_inventory_translator)
/// can reuse this same distance check for its own `canUseRealBlock` port, matching Java where
/// both `SingleChestInventoryTranslator` and `DoubleChestInventoryTranslator` independently call
/// the identical `BlockInventoryHolder#checkInteractionPosition`-shaped logic.
pub(super) fn check_interaction_position(session: &GeyserSession) -> bool {
    let last = session.last_interaction_player_position();
    let current = session.player_entity().base().position();
    is_within_interaction_range((current.x, current.y, current.z), last)
}

/// Pure distance check backing [`check_interaction_position`], split out so it's testable
/// without a full `GeyserSession`.
///
/// Mirrors `Vector3d#distance` compared against `BlockInventoryHolder#checkInteractionPosition`'s
/// `< 2` threshold.
fn is_within_interaction_range(current: (f32, f32, f32), last: (f32, f32, f32)) -> bool {
    let dx = current.0 - last.0;
    let dy = current.1 - last.1;
    let dz = current.2 - last.2;
    ((dx * dx + dy * dy + dz * dz) as f64).sqrt() < 2.0
}

/// Try to reuse a real block the player just interacted with as this inventory's holder,
/// instead of spawning a fake block.
///
/// Ported from: `BlockInventoryHolder#canUseRealBlock` and the anonymous
/// `BlockInventoryHolder#isValidBlock` override in
/// `SingleChestInventoryTranslator`'s Java constructor - see [`is_valid_chest_holder_block`]
/// for the full `isValidBlock` port.
///
/// Matches Java's `CUSTOM_BLOCK_STATE_OVERRIDES` guard: skips real-block reuse if the player
/// has a custom-block resource-pack override active at this position (via
/// `CustomBlockRegistryPopulator::has_vanilla_state_override`).
fn can_use_real_block(session: &GeyserSession, inventory: &mut Inventory) -> bool {
    if !check_interaction_position(session) {
        return false;
    }

    let pos = session.last_interaction_block_position();
    let java_id = session.chunk_cache().read().get_block_at(pos.0, pos.1, pos.2);

    if crate::registry::populator::CustomBlockRegistryPopulator::has_vanilla_state_override(java_id) {
        return false;
    }

    let identifier = match session
        .block_mappings()
        .and_then(|m| m.get_by_java_id(java_id).map(|b| b.identifier.clone()))
    {
        Some(identifier) => identifier,
        None => return false,
    };

    if !is_valid_chest_holder_block(session, pos, &identifier, java_id) {
        return false;
    }

    inventory.set_holder_position(pos);
    inventory.set_using_real_block(true);
    // Matches Java: `Generic9X3Container#setUsingRealBlock` sets `isBarrel = block ==
    // Blocks.BARREL` only on the real-block path - never for the fake/virtual chest block
    // spawned as a fallback (which is always a plain chest, see `prepare_inventory`'s fallback
    // branch below). Drives `ContainerSlotType::BARREL` vs `LEVEL_ENTITY` in
    // `InventoryTranslator::java_slot_to_bedrock_container`.
    inventory.set_is_barrel(identifier == "minecraft:barrel");
    send_custom_name(session, pos, inventory.title());

    true
}

/// Pure identity check backing [`is_valid_chest_holder_block`]'s ender-chest/barrel branch,
/// split out so it's testable without a full `GeyserSession`.
///
/// Matches Java's `isValidBlock`'s `blockState.is(Blocks.ENDER_CHEST) ||
/// blockState.is(Blocks.BARREL)` - an exact identifier match, deliberately NOT the
/// substring match `BlockMappings::get_chest_bedrock_runtime_id` uses elsewhere in this
/// file (which would incorrectly also match `minecraft:trapped_chest`).
fn is_reusable_block_identifier(identifier: &str) -> bool {
    identifier == "minecraft:ender_chest" || identifier == "minecraft:barrel"
}

/// Whether the block at `position` (Java identifier `identifier`, Java block state ID
/// `java_id`) can be reused as this single-chest inventory's holder.
///
/// Ported in full from the anonymous `BlockInventoryHolder#isValidBlock` override in
/// `SingleChestInventoryTranslator`'s Java constructor:
///
/// ```java
/// if (blockState.is(Blocks.ENDER_CHEST) || blockState.is(Blocks.BARREL)) {
///     // Can't have double ender chests or barrels
///     return true;
/// }
/// if (!super.isValidBlock(session, position, blockState)) {
///     return false;
/// } else if (blockState.getValue(Properties.CHEST_TYPE) != ChestType.SINGLE) {
///     // Add provision to ensure this isn't a double chest
///     return false;
/// } else {
///     // On 1.21.110 and above the client likes to merge single chests next to each other,
///     // even when we tell the client not to. So, check for chests left and right of this
///     // chest. If there is a chest facing the same way, there is a chance the client has
///     // merged them, and we can't use this block.
///     Direction facing = blockState.getValue(Properties.HORIZONTAL_FACING);
///     ...
/// }
/// ```
///
/// `super.isValidBlock`'s `validBlockClass.isInstance(block)` check (`validBlockClass =
/// ChestBlock.class`) is ported as "does `BlockRegistries::chest_type` have an entry for
/// this Java block state ID" - that registry is populated for exactly the `ChestBlock`-family
/// states (see `crate::level::block::chest_block::CHEST_BLOCK_IDENTIFIERS`), so its presence
/// is equivalent to the Java `instanceof` check without needing a separate identifier list
/// here.
fn is_valid_chest_holder_block(
    session: &GeyserSession,
    position: (i32, i32, i32),
    identifier: &str,
    java_id: i32,
) -> bool {
    if is_reusable_block_identifier(identifier) {
        return true;
    }

    let chest_type = match crate::registry::BlockRegistries::chest_type().get(&java_id) {
        Some(chest_type) => chest_type,
        None => return false, // Not a `ChestBlock`-family state.
    };
    if chest_type != crate::level::block::property::ChestType::Single {
        // Real double chest server-side - never reuse either half as a single-chest holder.
        return false;
    }

    let facing = match crate::registry::BlockRegistries::chest_horizontal_facing().get(&java_id) {
        Some(facing) => facing,
        None => return false,
    };

    let (left_dir, right_dir) = chest_left_right_directions(facing);
    !adjacent_chest_would_merge(session, position, left_dir, identifier, facing)
        && !adjacent_chest_would_merge(session, position, right_dir, identifier, facing)
}

/// The two directions Java checks for adjacent-chest client-side merging, given a chest's
/// `HORIZONTAL_FACING` value.
///
/// Pure function backing [`is_valid_chest_holder_block`], split out so it's testable without
/// a session. Ported from:
///
/// ```java
/// Vector3i left = position.add((facing.getAxis() == Axis.X ? Direction.SOUTH : Direction.WEST).getUnitVector());
/// Vector3i right = position.add((facing.getAxis() == Axis.X ? Direction.NORTH : Direction.EAST).getUnitVector());
/// ```
///
/// Returns `(left_direction, right_direction)`.
fn chest_left_right_directions(facing: Direction) -> (Direction, Direction) {
    if facing.axis() == Axis::X {
        (Direction::South, Direction::North)
    } else {
        (Direction::West, Direction::East)
    }
}

/// Whether the neighbor block in `direction` from `position` is the same chest block
/// (`identifier`) facing the same way (`facing`) - i.e. a state the Bedrock client might
/// visually merge with this chest even though the server treats them as two single chests.
///
/// Looks up the neighbor's Java block state, then delegates the actual comparison to
/// [`neighbor_would_merge`] (the pure, testable part).
fn adjacent_chest_would_merge(
    session: &GeyserSession,
    position: (i32, i32, i32),
    direction: Direction,
    identifier: &str,
    facing: Direction,
) -> bool {
    let offset = direction.unit_vector();
    let neighbor_pos = (position.0 + offset.x, position.1 + offset.y, position.2 + offset.z);

    let neighbor_java_id = session
        .chunk_cache()
        .read()
        .get_block_at(neighbor_pos.0, neighbor_pos.1, neighbor_pos.2);

    let neighbor_identifier = session
        .block_mappings()
        .and_then(|m| m.get_by_java_id(neighbor_java_id).map(|b| b.identifier.clone()));
    let neighbor_facing =
        crate::registry::BlockRegistries::chest_horizontal_facing().get(&neighbor_java_id);

    neighbor_would_merge(identifier, facing, neighbor_identifier.as_deref(), neighbor_facing)
}

/// Pure "would this neighbor visually merge with our chest" check backing
/// [`adjacent_chest_would_merge`], split out so it's testable without a session/world lookup.
///
/// Ported from Java's:
/// ```java
/// return (!leftState.is(blockState.block()) || leftState.getValue(Properties.HORIZONTAL_FACING) != facing)
///     && (!rightState.is(blockState.block()) || rightState.getValue(Properties.HORIZONTAL_FACING) != facing);
/// ```
/// inverted here (this function answers "would merge", the caller negates it) - a neighbor
/// only risks merging if it's the *same* chest block identifier facing the *same* direction.
fn neighbor_would_merge(
    identifier: &str,
    facing: Direction,
    neighbor_identifier: Option<&str>,
    neighbor_facing: Option<Direction>,
) -> bool {
    neighbor_identifier == Some(identifier) && neighbor_facing == Some(facing)
}

/// Send a `BlockEntityDataPacket` giving the holder block a custom name matching the
/// inventory's title.
///
/// Ported from: `BlockInventoryHolder#setCustomName`
fn send_custom_name(session: &GeyserSession, position: (i32, i32, i32), title: &str) {
    use bedrock_protocol_rs::packet::{BlockEntityDataPacket, BlockPosition};
    use std::collections::HashMap;

    let mut nbt_data: HashMap<String, nbtx::Value> = HashMap::new();
    nbt_data.insert("x".to_string(), nbtx::Value::Int(position.0));
    nbt_data.insert("y".to_string(), nbtx::Value::Int(position.1));
    nbt_data.insert("z".to_string(), nbtx::Value::Int(position.2));
    nbt_data.insert("CustomName".to_string(), nbtx::Value::String(title.to_string()));

    let compound = nbtx::Value::Compound(nbt_data);
    if let Ok(nbt_bytes) = nbtx::to_net_bytes(&compound) {
        let entity_packet = BlockEntityDataPacket {
            block_position: BlockPosition::new(position.0, position.1 as u32, position.2),
            data: nbt_bytes,
        };
        session.send_packet(&entity_packet);
    }
}

/// Find an available world space for a fake block
///
/// Tries to place above the player first, then below.
/// Returns None if no suitable position is found.
///
/// `pub(super)` so [`double_chest_inventory_translator`](super::double_chest_inventory_translator)
/// can share this - matches Java where both chest translators call the same static
/// `InventoryUtils.findAvailableWorldSpace`.
pub(super) fn find_available_world_space(session: &GeyserSession) -> Option<(i32, i32, i32)> {
    let player_pos = session.player_entity().base().position();
    let player_x = player_pos.x as i32;
    let player_y = player_pos.y as i32;
    let player_z = player_pos.z as i32;

    // Get dimension bounds
    let dimension = session.bedrock_dimension();
    let (min_y, max_y) = match dimension {
        0 => (0, 255),   // Overworld (old)
        1 => (0, 127),   // Nether
        2 => (0, 255),   // End
        _ => (-64, 319), // Modern overworld with extended height
    };

    // Try above player first
    let above_y = player_y + 3;
    if above_y >= min_y && above_y < max_y && can_use_world_space(session, player_x, above_y, player_z) {
        return Some((player_x, above_y, player_z));
    }

    // Try below player
    let below_y = player_y - 4;
    if below_y >= min_y && below_y < max_y && can_use_world_space(session, player_x, below_y, player_z) {
        return Some((player_x, below_y, player_z));
    }

    None
}

/// Check if a position can be used for a fake block
///
/// Avoids positions with block entities since they need complex restoration.
fn can_use_world_space(session: &GeyserSession, x: i32, y: i32, z: i32) -> bool {
    let chunk_cache = session.chunk_cache().read();
    let block_state = chunk_cache.get_block_at(x, y, z);
    // Simple check - if block state is 0 (air) it's safe
    block_state == 0
}

/// Reset the block at the given position back to its original state
///
/// `pub(super)` so [`double_chest_inventory_translator`](super::double_chest_inventory_translator)
/// can reuse this for resetting each half of its fake chest pair.
pub(super) fn reset_block_at(session: &GeyserSession, pos: (i32, i32, i32)) {
    use bedrock_protocol_rs::packet::UpdateBlockPacket;

    // Get the real block from chunk cache
    let real_block = {
        let chunk_cache = session.chunk_cache().read();
        chunk_cache.get_block_at(pos.0, pos.1, pos.2)
    };

    // Convert Java block state to Bedrock runtime ID
    let bedrock_runtime_id: u32 = if real_block == 0 {
        0 // Air
    } else {
        crate::registry::BlockRegistries::get_default_mappings()
            .map(|mappings| {
                mappings
                    .get_by_java_id(real_block)
                    .map(|m| m.bedrock_runtime_id as u32)
                    .unwrap_or(0)
            })
            .unwrap_or(0)
    };

    let packet = UpdateBlockPacket::with_flag_all_priority(pos.0, pos.1, pos.2, bedrock_runtime_id);
    session.send_packet(&packet);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_chest_creation() {
        let translator = SingleChestInventoryTranslator::standard();
        assert_eq!(translator.size(), 27);
        assert_eq!(translator.padded_size(), 27);
    }

    #[test]
    fn test_slot_type_default() {
        let container =
            Generic9X3Container::new(1, "Test".to_string(), crate::inventory::ContainerType::Generic9x3);
        let translator = SingleChestInventoryTranslator::standard();
        assert_eq!(
            translator.slot_type(&container),
            ContainerSlotType::LevelEntity
        );
    }

    #[test]
    fn test_slot_type_barrel() {
        let mut container = Generic9X3Container::new(
            1,
            "Barrel".to_string(),
            crate::inventory::ContainerType::Generic9x3,
        );
        container.set_is_barrel(true);
        let translator = SingleChestInventoryTranslator::standard();
        assert_eq!(translator.slot_type(&container), ContainerSlotType::Barrel);
    }

    #[test]
    fn test_item_place_rejection() {
        let container =
            Generic9X3Container::new(1, "Test".to_string(), crate::inventory::ContainerType::Generic9x3);
        let translator = SingleChestInventoryTranslator::standard();

        // Valid slot (within size)
        assert!(!translator.should_reject_item_place(
            &container,
            ContainerSlotType::LevelEntity,
            0,
            ContainerSlotType::Inventory,
            0
        ));

        // Invalid slot (at or beyond size)
        assert!(translator.should_reject_item_place(
            &container,
            ContainerSlotType::LevelEntity,
            27,
            ContainerSlotType::Inventory,
            0
        ));
    }

    #[test]
    fn test_reusable_block_identifier_ender_chest_and_barrel() {
        assert!(is_reusable_block_identifier("minecraft:ender_chest"));
        assert!(is_reusable_block_identifier("minecraft:barrel"));
    }

    #[test]
    fn test_reusable_block_identifier_rejects_plain_and_trapped_chest() {
        // Plain/trapped chests are NOT unconditionally reusable like ender_chest/barrel -
        // they go through the chest_type/facing merge-check in
        // `is_valid_chest_holder_block` instead (see its tests below).
        assert!(!is_reusable_block_identifier("minecraft:chest"));
        // Must be an exact match, not a substring match (unlike
        // `BlockMappings::get_chest_bedrock_runtime_id`'s `.contains("chest")`).
        assert!(!is_reusable_block_identifier("minecraft:trapped_chest"));
        assert!(!is_reusable_block_identifier("minecraft:stone"));
    }

    #[test]
    fn test_chest_left_right_directions_x_axis_facing() {
        // facing east/west -> axis X -> left=South, right=North.
        assert_eq!(
            chest_left_right_directions(Direction::East),
            (Direction::South, Direction::North)
        );
        assert_eq!(
            chest_left_right_directions(Direction::West),
            (Direction::South, Direction::North)
        );
    }

    #[test]
    fn test_chest_left_right_directions_z_axis_facing() {
        // facing north/south -> axis Z -> left=West, right=East.
        assert_eq!(
            chest_left_right_directions(Direction::North),
            (Direction::West, Direction::East)
        );
        assert_eq!(
            chest_left_right_directions(Direction::South),
            (Direction::West, Direction::East)
        );
    }

    #[test]
    fn test_neighbor_would_merge_same_block_same_facing() {
        assert!(neighbor_would_merge(
            "minecraft:chest",
            Direction::North,
            Some("minecraft:chest"),
            Some(Direction::North)
        ));
    }

    #[test]
    fn test_neighbor_would_merge_different_block() {
        // A trapped chest next to a plain chest never merges, even facing the same way.
        assert!(!neighbor_would_merge(
            "minecraft:chest",
            Direction::North,
            Some("minecraft:trapped_chest"),
            Some(Direction::North)
        ));
    }

    #[test]
    fn test_neighbor_would_merge_different_facing() {
        assert!(!neighbor_would_merge(
            "minecraft:chest",
            Direction::North,
            Some("minecraft:chest"),
            Some(Direction::South)
        ));
    }

    #[test]
    fn test_neighbor_would_merge_no_neighbor_data() {
        // Neighbor isn't a chest-family block at all (no facing registered) or air/other.
        assert!(!neighbor_would_merge("minecraft:chest", Direction::North, Some("minecraft:stone"), None));
        assert!(!neighbor_would_merge("minecraft:chest", Direction::North, None, None));
    }

    #[test]
    fn test_within_interaction_range_close_position() {
        assert!(is_within_interaction_range((10.0, 64.0, 10.0), (10.5, 64.0, 10.0)));
        assert!(is_within_interaction_range((0.0, 0.0, 0.0), (0.0, 0.0, 0.0)));
    }

    #[test]
    fn test_within_interaction_range_far_position() {
        // Player has moved far from where they interacted with the block - this could be
        // a virtual inventory unrelated to that earlier interaction.
        assert!(!is_within_interaction_range((10.0, 64.0, 10.0), (20.0, 64.0, 10.0)));
    }
}
