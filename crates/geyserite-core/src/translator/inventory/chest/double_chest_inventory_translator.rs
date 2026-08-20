//! Double chest inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/DoubleChestInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest/DoubleChestInventoryTranslator.java

use crate::inventory::Inventory;
use crate::level::block::property::ChestType;
use crate::level::physics::Direction;
use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use bedrock_protocol_rs::packet::{ContainerClosePacket, ContainerOpenPacket, ContainerType};

use super::single_chest_inventory_translator::{
    check_interaction_position, find_available_world_space, reset_block_at,
};

/// Size of a double chest inventory
pub const DOUBLE_CHEST_SIZE: usize = 54;

/// Translator for double chest inventories (54 slots)
///
/// This translator handles opening and closing double chest inventories
/// on the Bedrock client. It creates a pair of virtual chest blocks if
/// a real double chest is not available at the interaction location.
///
/// The translation process:
/// 1. `prepare_inventory` - Creates virtual chest blocks or uses real ones
/// 2. `open_inventory` - Sends ContainerOpenPacket with CONTAINER type
/// 3. `close_inventory` - Sends ContainerClosePacket and restores blocks
///
/// # Not currently wired into the live `InventoryTranslatorRegistry`
///
/// See the equivalent section on
/// [`SingleChestInventoryTranslator`](super::single_chest_inventory_translator::SingleChestInventoryTranslator)'s
/// doc comment - the same gap applies here: `translator/inventory/mod.rs::init_registry()`
/// registers `Generic9x6` (54-slot double chests) to
/// `translator::inventory::base::BlockInventoryTranslator`, which always spawns a fake block
/// pair and never attempts real-block reuse. Nothing constructs a
/// `DoubleChestInventoryTranslator` outside its own unit tests.
pub struct DoubleChestInventoryTranslator {
    /// The size of inventories this translator handles
    size: usize,
}

impl DoubleChestInventoryTranslator {
    /// Create a new double chest translator for the given size
    ///
    /// Java's constructor also resolves a `defaultJavaBlockState` (a plain chest, facing
    /// north, `CHEST_TYPE` single) up front via a `defaultBlockState()`/`withValue()` block
    /// builder API this port doesn't have. Instead, [`prepare_inventory`](Self::prepare_inventory)
    /// defers to [`crate::registry::BlockMappings::get_chest_bedrock_runtime_id`] at
    /// fake-block-placement time, matching what `SingleChestInventoryTranslator::prepare_inventory`
    /// already does for its single fake chest block. `CHEST_TYPE`/facing aren't meaningful for
    /// the fake-block path anyway, since Bedrock links a fake pair purely through the
    /// `pairx`/`pairz` block-entity NBT, not through block state.
    pub fn new(size: usize) -> Self {
        Self { size }
    }

    /// Create a translator for standard 54-slot double chests
    pub fn standard() -> Self {
        Self::new(DOUBLE_CHEST_SIZE)
    }

    /// Prepare the inventory for display.
    ///
    /// For double chests, this:
    /// 1. Checks if a real (already-paired) double chest exists at the last interaction
    ///    position - see [`can_use_real_block`] for exactly what this does and does not cover.
    /// 2. If not, finds available world space and sends a pair of fake chest blocks
    ///    (`position` and `position + (1, 0, 0)`), each carrying `pairx`/`pairz`/`pairlead`
    ///    block-entity NBT so Bedrock renders them as one connected double chest.
    ///
    /// Returns true if preparation was successful.
    pub fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        use bedrock_protocol_rs::packet::UpdateBlockPacket;

        tracing::debug!(
            "Preparing double chest inventory: java_id={}, size={}",
            inventory.java_id(),
            self.size
        );

        if can_use_real_block(session, inventory) {
            tracing::debug!(
                "Reusing real double chest block at {:?} for '{}'",
                inventory.holder_position(),
                inventory.title()
            );
            return true;
        }

        let position = match find_available_world_space(session) {
            Some(pos) => pos,
            None => {
                tracing::warn!("Could not find available world space for double chest inventory");
                return false;
            }
        };
        let pair_position = (position.0 + 1, position.1, position.2);

        let block_runtime_id = session
            .block_mappings()
            .and_then(|m| m.get_chest_bedrock_runtime_id())
            .unwrap_or(0);

        // First half of the pair.
        let block_packet = UpdateBlockPacket::with_flag_all_priority(
            position.0,
            position.1,
            position.2,
            block_runtime_id,
        );
        session.send_packet(&block_packet);
        send_fake_pair_tag(session, position, pair_position, inventory.title(), false);

        // Second half of the pair.
        let pair_block_packet = UpdateBlockPacket::with_flag_all_priority(
            pair_position.0,
            pair_position.1,
            pair_position.2,
            block_runtime_id,
        );
        session.send_packet(&pair_block_packet);
        send_fake_pair_tag(session, pair_position, position, inventory.title(), true);

        inventory.set_holder_position(position);
        inventory.set_using_real_block(false);

        tracing::debug!(
            "Prepared fake double chest block pair at {:?}/{:?} for '{}'",
            position,
            pair_position,
            inventory.title()
        );

        true
    }

    /// Open the inventory on the Bedrock client.
    ///
    /// Sends ContainerOpenPacket with:
    /// - id: container's bedrock ID
    /// - type: ContainerType::CONTAINER
    /// - position: holder position (virtual or real block, always the "left" half)
    pub fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        let pos = inventory.holder_position();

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
            "Opened double chest inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    /// Close the inventory on the Bedrock client.
    ///
    /// Sends ContainerClosePacket if displayed, then restores both halves of any fake
    /// block pair to their real state via UpdateBlockPacket. No block is restored if a
    /// real block was reused (`is_using_real_block()`), matching Java: "No need to reset a
    /// block since we didn't change any blocks."
    pub fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, force: bool) {
        if force || inventory.is_displayed() {
            let packet = ContainerClosePacket::server_close(inventory.bedrock_id() as i8);
            session.send_packet(&packet);
        }

        if !inventory.is_using_real_block() {
            let pos = inventory.holder_position();
            if pos != (0, 0, 0) {
                reset_block_at(session, pos);
                reset_block_at(session, (pos.0 + 1, pos.1, pos.2));
                tracing::debug!("Reset fake double chest block pair at {:?}/{:?}", pos, (pos.0 + 1, pos.1, pos.2));
            }
        }

        inventory.set_displayed(false);

        tracing::debug!("Closed double chest inventory {}", inventory.bedrock_id());
    }

    /// Get the inventory size this translator handles
    pub fn size(&self) -> usize {
        self.size
    }
}

impl Default for DoubleChestInventoryTranslator {
    fn default() -> Self {
        Self::standard()
    }
}

/// Try to reuse a real, already-paired double chest block the player just interacted with as
/// this inventory's holder, instead of spawning a fake block pair.
///
/// Ported from: `DoubleChestInventoryTranslator#canUseRealBlock`.
///
/// Not ported: Java's `CUSTOM_BLOCK_STATE_OVERRIDES` guard - see
/// [`single_chest_inventory_translator::can_use_real_block`](super::single_chest_inventory_translator)'s
/// doc comment for why (same registry, same gap, same reasoning - not duplicated here).
fn can_use_real_block(session: &GeyserSession, inventory: &mut Inventory) -> bool {
    if !check_interaction_position(session) {
        return false;
    }

    let pos = session.last_interaction_block_position();
    let java_id = session.chunk_cache().read().get_block_at(pos.0, pos.1, pos.2);

    // Presence in `chest_type()` means this Java block state belongs to a `ChestBlock`-family
    // block (matches Java's `state.block() instanceof ChestBlock`); a value other than `Single`
    // means it's one half of an already-formed, already-paired double chest.
    let chest_type = match BlockRegistries::chest_type().get(&java_id) {
        Some(chest_type) if chest_type != ChestType::Single => chest_type,
        _ => return false,
    };
    let facing = match BlockRegistries::chest_horizontal_facing().get(&java_id) {
        Some(facing) => facing,
        None => return false,
    };

    inventory.set_holder_position(pos);
    inventory.set_using_real_block(true);

    send_real_block_custom_name(session, pos, inventory.title(), facing, chest_type);

    true
}

/// Send a `BlockEntityDataPacket` for one half of a *real, already-paired* double chest,
/// giving it a custom name and the `pairx`/`pairz`/`pairlead` fields describing where its
/// other half is.
///
/// Ported from: `DoubleChestInventoryTranslator#canUseRealBlock`'s tag-building block, which
/// calls the static `DoubleChestBlockEntityTranslator#translateChestValue` helper. That Java
/// helper only sets `pairlead` when the chest is the "right" (non-left) half - matching that
/// exactly here (unlike [`send_fake_pair_tag`], which always sets `pairlead` for both halves
/// of a synthesized fake pair).
fn send_real_block_custom_name(
    session: &GeyserSession,
    position: (i32, i32, i32),
    title: &str,
    facing: Direction,
    chest_type: ChestType,
) {
    let (pair_x, pair_z, is_left) = pair_offset(position.0, position.2, facing, chest_type);

    let mut fields = vec![
        ("pairx".to_string(), nbtx::Value::Int(pair_x)),
        ("pairz".to_string(), nbtx::Value::Int(pair_z)),
    ];
    if !is_left {
        fields.push(("pairlead".to_string(), nbtx::Value::Byte(1)));
    }

    send_chest_tag(session, position, title, fields);
}

/// Send a `BlockEntityDataPacket` for one half of a *fake, synthesized* double chest pair.
///
/// Ported from: `DoubleChestInventoryTranslator#prepareInventory`'s two `BlockEntityDataPacket`
/// sends. Unlike [`send_real_block_custom_name`], `pairlead` is always explicitly set (`false`
/// for the first/left half, `true` for the second/right half) since Java's fake-block path
/// builds the tag by hand rather than through `translateChestValue`.
fn send_fake_pair_tag(
    session: &GeyserSession,
    position: (i32, i32, i32),
    pair_position: (i32, i32, i32),
    title: &str,
    pair_lead: bool,
) {
    let fields = vec![
        ("pairx".to_string(), nbtx::Value::Int(pair_position.0)),
        ("pairz".to_string(), nbtx::Value::Int(pair_position.2)),
        ("pairlead".to_string(), nbtx::Value::Byte(pair_lead as i8)),
    ];

    send_chest_tag(session, position, title, fields);
}

/// Build and send a `Chest`-id `BlockEntityDataPacket` with `x`/`y`/`z`/`CustomName` plus the
/// given extra fields.
///
/// Shared plumbing backing [`send_real_block_custom_name`] and [`send_fake_pair_tag`] - Java
/// builds both via `NbtMapBuilder`/`BlockEntityTranslator.getConstantBedrockTag`, which this
/// mirrors with a plain NBT compound (matching the pattern already used by
/// [`single_chest_inventory_translator`](super::single_chest_inventory_translator)'s
/// `send_custom_name`).
fn send_chest_tag(
    session: &GeyserSession,
    position: (i32, i32, i32),
    title: &str,
    extra_fields: Vec<(String, nbtx::Value)>,
) {
    use bedrock_protocol_rs::packet::{BlockEntityDataPacket, BlockPosition};
    use std::collections::HashMap;

    let mut nbt_data: HashMap<String, nbtx::Value> = HashMap::new();
    nbt_data.insert("id".to_string(), nbtx::Value::String("Chest".to_string()));
    nbt_data.insert("x".to_string(), nbtx::Value::Int(position.0));
    nbt_data.insert("y".to_string(), nbtx::Value::Int(position.1));
    nbt_data.insert("z".to_string(), nbtx::Value::Int(position.2));
    nbt_data.insert("CustomName".to_string(), nbtx::Value::String(title.to_string()));
    for (key, value) in extra_fields {
        nbt_data.insert(key, value);
    }

    let compound = nbtx::Value::Compound(nbt_data);
    if let Ok(nbt_bytes) = nbtx::to_net_bytes(&compound) {
        let entity_packet = BlockEntityDataPacket {
            block_position: BlockPosition::new(position.0, position.1 as u32, position.2),
            data: nbt_bytes,
        };
        session.send_packet(&entity_packet);
    }
}

/// Compute the position of a double chest's other half, plus whether `chest_type` is the
/// "left" half, given the chest's own position and block-state properties.
///
/// Pure function backing [`send_real_block_custom_name`], split out so it's testable without a
/// full `GeyserSession`.
///
/// Ported from: `DoubleChestBlockEntityTranslator#translateChestValue`'s facing switch.
fn pair_offset(x: i32, z: i32, facing: Direction, chest_type: ChestType) -> (i32, i32, bool) {
    let is_left = chest_type == ChestType::Left;
    let (pair_x, pair_z) = match facing {
        Direction::East => (x, z + if is_left { 1 } else { -1 }),
        Direction::West => (x, z + if is_left { -1 } else { 1 }),
        Direction::South => (x + if is_left { -1 } else { 1 }, z),
        Direction::North => (x + if is_left { 1 } else { -1 }, z),
        // Chests never expose a vertical HORIZONTAL_FACING value; matches Java's switch,
        // which has no default/UP/DOWN case either.
        Direction::Up | Direction::Down => (x, z),
    };
    (pair_x, pair_z, is_left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_double_chest_creation() {
        let translator = DoubleChestInventoryTranslator::standard();
        assert_eq!(translator.size(), 54);
    }

    #[test]
    fn test_pair_offset_left_east() {
        // Left chest facing east - pair is at z+1, and is NOT pairlead (is_left = true).
        assert_eq!(pair_offset(0, 0, Direction::East, ChestType::Left), (0, 1, true));
    }

    #[test]
    fn test_pair_offset_right_east() {
        // Right chest facing east - pair is at z-1, and IS pairlead (is_left = false).
        assert_eq!(pair_offset(0, 0, Direction::East, ChestType::Right), (0, -1, false));
    }

    #[test]
    fn test_pair_offset_left_west() {
        assert_eq!(pair_offset(0, 0, Direction::West, ChestType::Left), (0, -1, true));
    }

    #[test]
    fn test_pair_offset_right_west() {
        assert_eq!(pair_offset(0, 0, Direction::West, ChestType::Right), (0, 1, false));
    }

    #[test]
    fn test_pair_offset_left_south() {
        assert_eq!(pair_offset(5, 10, Direction::South, ChestType::Left), (4, 10, true));
    }

    #[test]
    fn test_pair_offset_right_south() {
        assert_eq!(pair_offset(5, 10, Direction::South, ChestType::Right), (6, 10, false));
    }

    #[test]
    fn test_pair_offset_left_north() {
        assert_eq!(pair_offset(5, 10, Direction::North, ChestType::Left), (6, 10, true));
    }

    #[test]
    fn test_pair_offset_right_north() {
        assert_eq!(pair_offset(5, 10, Direction::North, ChestType::Right), (4, 10, false));
    }

    /// Regression test: before this fix, `prepare_inventory`/`open_inventory`/`close_inventory`
    /// were no-op stubs that only logged and returned `true` unconditionally - they never sent
    /// any packets and never attempted real-block reuse. This asserts the pure `pair_offset`
    /// helper backing the real-block-reuse path actually matches Java's
    /// `DoubleChestBlockEntityTranslator#translateChestValue`, not just a placeholder value.
    #[test]
    fn test_pair_offset_matches_java_not_placeholder() {
        // A left chest facing north at (0,0) must NOT pair with itself or with (0,0) - the old
        // stub had no logic at all, so this is the simplest possible "it actually computes
        // something" regression guard.
        let (px, pz, is_left) = pair_offset(0, 0, Direction::North, ChestType::Left);
        assert_ne!((px, pz), (0, 0));
        assert!(is_left);
    }
}
