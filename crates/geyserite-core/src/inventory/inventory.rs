//! Base inventory implementation
//!
//! Ported from: org/geysermc/geyser/inventory/Inventory.java
//! Ported from: org/geysermc/geyser/inventory/CartographyContainer.java
//! Ported from: org/geysermc/geyser/inventory/Generic9X3Container.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/Inventory.java

use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};

use super::click::StateIds;
use super::item_stack::GeyserItemStack;
use bedrock_protocol_rs::packet::EnchantOptionData;
use geyserite_protocol_java::packets::{ClientboundMerchantOffersPacket, VillagerTradeOffer};

/// Mutable Anvil-specific state, matching Java's `AnvilContainer` fields.
///
/// Bundled behind one lock (rather than per-field atomics) because
/// `InventoryTranslator::update_inventory`/`update_slot` only receive `&Inventory`, and
/// `GeyserItemStack`/`String` aren't atomic-friendly.
struct AnvilState {
    /// Rename text from client (Java's `newName`).
    rename_text: Option<String>,
    /// Level cost received as a window property from Java (Java's `javaLevelCost`).
    java_level_cost: i32,
    /// Whether `java_level_cost` can be used - it can be outdated or not sent at all.
    use_java_level_cost: bool,
    /// The input item the last time `updateInventoryState` ran, for change detection.
    last_input: GeyserItemStack,
    /// The material item the last time `updateInventoryState` ran, for change detection.
    last_material: GeyserItemStack,
    /// The Java slot `AnvilInventoryUpdater` last hijacked the repair cost of, or `-1`.
    last_target_slot: i32,
}

impl AnvilState {
    fn new() -> Self {
        Self {
            rename_text: None,
            java_level_cost: 0,
            use_java_level_cost: false,
            last_input: GeyserItemStack::EMPTY,
            last_material: GeyserItemStack::EMPTY,
            last_target_slot: -1,
        }
    }
}

/// What a villager offers.
///
/// Ported from: org/geysermc/geyser/inventory/MerchantContainer.java
#[derive(Debug, Default)]
pub struct MerchantState {
    pub trades: Vec<VillagerTradeOffer>,
    pub trade_experience: i32,
    /// Offers that arrived before the window could be opened
    pub pending_offers: Option<ClientboundMerchantOffersPacket>,
}

/// Java container types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContainerType {
    // Chest variants
    Generic9x1,
    Generic9x2,
    Generic9x3,
    Generic9x4,
    Generic9x5,
    Generic9x6,
    Generic3x3,

    // Furnaces
    Furnace,
    BlastFurnace,
    Smoker,

    // Workstations
    Anvil,
    Beacon,
    BrewingStand,
    Cartography,
    Crafter3x3,
    Crafting,
    Enchantment,
    Grindstone,
    Loom,
    Smithing,
    Stonecutter,

    // Storage
    Hopper,
    ShulkerBox,

    // Entity-based
    Merchant,
    Lectern,
}

/// One mutable `GeyserEnchantOption` state entry.
///
/// Ported from: `org.geysermc.geyser.inventory.GeyserEnchantOption`.
#[derive(Debug, Clone, Copy)]
pub struct EnchantOptionState {
    pub java_index: usize,
    pub xp_cost: i32,
    pub bedrock_enchant_index: i32,
    pub level: i32,
    changed: bool,
}

impl EnchantOptionState {
    fn new(java_index: usize) -> Self {
        Self {
            java_index,
            xp_cost: 0,
            bedrock_enchant_index: -1,
            level: -1,
            changed: false,
        }
    }
}

/// Field being updated by Java's enchanting-container property stream.
#[derive(Debug, Clone, Copy)]
pub enum EnchantOptionField {
    XpCost,
    BedrockEnchantIndex,
    Level,
}

impl ContainerType {
    /// Get the default size for this container type
    pub fn default_size(&self) -> usize {
        match self {
            Self::Generic9x1 => 9,
            Self::Generic9x2 => 18,
            Self::Generic9x3 => 27,
            Self::Generic9x4 => 36,
            Self::Generic9x5 => 45,
            Self::Generic9x6 => 54,
            Self::Generic3x3 => 9,
            Self::Furnace | Self::BlastFurnace | Self::Smoker => 3,
            Self::Anvil => 3,
            Self::Beacon => 1,
            Self::BrewingStand => 5,
            Self::Cartography => 3,
            Self::Crafter3x3 => 9,
            Self::Crafting => 10, // 9 crafting grid + 1 output
            Self::Enchantment => 2,
            Self::Grindstone => 3,
            Self::Hopper => 5,
            Self::Loom => 4,
            Self::Merchant => 3,
            Self::ShulkerBox => 27,
            Self::Smithing => 4,
            Self::Stonecutter => 2,
            Self::Lectern => 1,
        }
    }

    /// Get ContainerType from Java container type registry ID
    ///
    /// Registry ordering from Minecraft 1.21.4 (protocol 774)
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Generic9x1),
            1 => Some(Self::Generic9x2),
            2 => Some(Self::Generic9x3),
            3 => Some(Self::Generic9x4),
            4 => Some(Self::Generic9x5),
            5 => Some(Self::Generic9x6),
            6 => Some(Self::Generic3x3),
            7 => Some(Self::Crafter3x3),
            8 => Some(Self::Anvil),
            9 => Some(Self::Beacon),
            10 => Some(Self::BlastFurnace),
            11 => Some(Self::BrewingStand),
            12 => Some(Self::Crafting),
            13 => Some(Self::Enchantment),
            14 => Some(Self::Furnace),
            15 => Some(Self::Grindstone),
            16 => Some(Self::Hopper),
            17 => Some(Self::Lectern),
            18 => Some(Self::Loom),
            19 => Some(Self::Merchant),
            20 => Some(Self::ShulkerBox),
            21 => Some(Self::Smithing),
            22 => Some(Self::Smoker),
            23 => Some(Self::Cartography),
            24 => Some(Self::Stonecutter),
            _ => None,
        }
    }
}

/// Base inventory that stores items
pub struct Inventory {
    /// Java inventory ID
    java_id: i32,
    /// Bedrock inventory ID
    bedrock_id: i32,
    /// Inventory state IDs for sync, see `ClickPlan::execute`
    state_ids: StateIds,
    /// Number of slots
    size: usize,
    /// Container type (if applicable)
    container_type: Option<ContainerType>,
    /// Inventory title
    title: String,
    /// Stored items
    items: Vec<GeyserItemStack>,
    /// Container properties (furnace progress, brewing stand fuel, etc.)
    properties: HashMap<i32, i32>,
    /// Mutable Java enchanting-option state. Java's `GeyserEnchantOption` tracks each field
    /// independently so a level update only emits a new Bedrock option when something changed.
    enchant_options: [EnchantOptionState; 3],
    /// The three options last exposed to Bedrock. Java initializes these with invalid options
    /// and replaces only the changed entry before sending the complete fixed-size array.
    enchant_option_data: [EnchantOptionData; 3],
    /// Holder position (for block inventories)
    holder_position: (i32, i32, i32),
    /// Holder entity ID (for entity inventories)
    holder_id: i64,
    /// Whether this inventory is currently displayed
    displayed: bool,
    /// Current Bedrock page (for lecterns only, 0-indexed)
    /// Each Bedrock page represents 2 Java pages (like an open book showing left+right)
    lectern_page: AtomicI32,
    /// Maximum Bedrock page accepted for this lectern.
    ///
    /// Java books have at most 100 single pages, represented as 50 two-page
    /// spreads on Bedrock. The value is replaced with the real book page count
    /// when the lectern book arrives.
    lectern_max_pages: AtomicI32,
    /// Whether the lectern book is from player inventory (virtual lectern)
    /// rather than an actual lectern block
    is_virtual_lectern: bool,
    /// Whether using a real block (vs a fake block spawned by Geyser)
    using_real_block: bool,
    /// Whether the real block backing this inventory is a barrel.
    ///
    /// Ported from: `Generic9X3Container#isBarrel` - Bedrock uses `ContainerSlotType::BARREL`
    /// instead of `LEVEL_ENTITY` for barrel containers; this is the only difference between a
    /// chest and a barrel from a slot-type perspective. Only ever set true when
    /// [`use_real_block`](Self::use_real_block) is called for an actual barrel block - matches Java,
    /// where `Generic9X3Container#setUsingRealBlock` only sets `isBarrel` on the real-block path,
    /// never for the fake/virtual chest block Geyser spawns as a fallback.
    is_barrel: bool,
    /// Whether the real block is a dropper, which only differs from a dispenser for Bedrock.
    ///
    /// Ported from: `Generic3X3Container#isDropper`
    is_dropper: bool,
    /// Hash of the book item currently displayed in a lectern, 0 if none received yet.
    ///
    /// Based on Java's `LecternContainer#currentBookHash`. Used to detect book content
    /// changes and to know whether we've ever received book content for this lectern
    /// (Java instead checks `blockEntityTag != null`; we don't cache the built tag, so
    /// the hash doubles as that signal, matching Java's own `oldBookHash == 0` check in
    /// `LecternInventoryTranslator#updateInventory`).
    ///
    /// This is an `AtomicI32` (rather than a plain field mutated via `&mut self`) because
    /// `InventoryTranslator::update_inventory` only receives `&Inventory`.
    current_book_hash: AtomicI32,
    /// The Java button of the recipe chosen in a stonecutter, -1 as long as there is none
    ///
    /// Ported from: `StonecutterContainer#stonecutterButton`
    pub stonecutter_button: i32,
    /// Ported from: `CrafterContainer#triggered`
    pub crafter_triggered: bool,
    /// A bit for every slot of a crafter that must stay empty
    ///
    /// Ported from: `CrafterContainer#disabledSlotsMask`
    crafter_disabled_slots: i16,
    pub merchant: MerchantState,
    /// Anvil-specific mutable state, see [`AnvilState`]. Only meaningful for anvil inventories.
    anvil_state: parking_lot::RwLock<AnvilState>,
}

impl Inventory {
    /// Player inventory offset (main inventory starts at slot 9)
    pub const PLAYER_INVENTORY_OFFSET: usize = 9;
    /// Player inventory size (main + hotbar)
    pub const PLAYER_INVENTORY_SIZE: usize = 36;

    /// Create a new inventory
    pub fn new(java_id: i32, size: usize, container_type: Option<ContainerType>) -> Self {
        Self::with_title(java_id, size, container_type, "Inventory".to_string())
    }

    /// Create a new inventory with a title
    pub fn with_title(
        java_id: i32,
        size: usize,
        container_type: Option<ContainerType>,
        title: String,
    ) -> Self {
        // Bedrock ID should stay in 1-100 range
        let bedrock_id = if java_id <= 100 {
            java_id
        } else {
            (java_id % 100) + 1
        };

        let items = vec![GeyserItemStack::EMPTY; size];

        Self {
            java_id,
            bedrock_id,
            state_ids: StateIds { current: 0, next: -1 },
            size,
            container_type,
            title,
            items,
            properties: HashMap::new(),
            enchant_options: std::array::from_fn(EnchantOptionState::new),
            enchant_option_data: std::array::from_fn(|index| {
                EnchantOptionData::new(
                    0,
                    index as i32 + 16,
                    vec![],
                    vec![],
                    vec![],
                    "eclipselikesshells".to_string(),
                    0,
                )
            }),
            holder_position: (0, 0, 0),
            holder_id: -1,
            displayed: false,
            lectern_page: AtomicI32::new(0),
            lectern_max_pages: AtomicI32::new(50),
            is_virtual_lectern: false,
            using_real_block: false,
            is_barrel: false,
            is_dropper: false,
            current_book_hash: AtomicI32::new(0),
            stonecutter_button: -1,
            crafter_triggered: false,
            crafter_disabled_slots: 0,
            merchant: MerchantState::default(),
            anvil_state: parking_lot::RwLock::new(AnvilState::new()),
        }
    }

    /// Java's `AnvilContainer.getNewName()`/`setNewName()`.
    pub fn anvil_rename_text(&self) -> Option<String> {
        self.anvil_state.read().rename_text.clone()
    }

    pub fn set_anvil_rename_text(&self, text: Option<String>) {
        self.anvil_state.write().rename_text = text;
    }

    /// Java's `AnvilContainer.getJavaLevelCost()`/`setJavaLevelCost()`.
    pub fn anvil_java_level_cost(&self) -> i32 {
        self.anvil_state.read().java_level_cost
    }

    pub fn set_anvil_java_level_cost(&self, cost: i32) {
        self.anvil_state.write().java_level_cost = cost;
    }

    /// Java's `AnvilContainer.isUseJavaLevelCost()`/`setUseJavaLevelCost()`.
    pub fn anvil_use_java_level_cost(&self) -> bool {
        self.anvil_state.read().use_java_level_cost
    }

    pub fn set_anvil_use_java_level_cost(&self, use_it: bool) {
        self.anvil_state.write().use_java_level_cost = use_it;
    }

    /// Java's `AnvilContainer.getLastInput()`/`setLastInput()`.
    pub fn anvil_last_input(&self) -> GeyserItemStack {
        self.anvil_state.read().last_input.clone()
    }

    pub fn set_anvil_last_input(&self, item: GeyserItemStack) {
        self.anvil_state.write().last_input = item;
    }

    /// Java's `AnvilContainer.getLastMaterial()`/`setLastMaterial()`.
    pub fn anvil_last_material(&self) -> GeyserItemStack {
        self.anvil_state.read().last_material.clone()
    }

    pub fn set_anvil_last_material(&self, item: GeyserItemStack) {
        self.anvil_state.write().last_material = item;
    }

    /// Java's `AnvilContainer.getLastTargetSlot()`/`setLastTargetSlot()`.
    pub fn anvil_last_target_slot(&self) -> i32 {
        self.anvil_state.read().last_target_slot
    }

    pub fn set_anvil_last_target_slot(&self, slot: i32) {
        self.anvil_state.write().last_target_slot = slot;
    }

    /// Update one property of a Java enchanting option and return whether it changed.
    pub fn update_enchant_option(
        &mut self,
        slot: usize,
        field: EnchantOptionField,
        value: i32,
    ) -> bool {
        let Some(option) = self.enchant_options.get_mut(slot) else {
            return false;
        };
        let target = match field {
            EnchantOptionField::XpCost => &mut option.xp_cost,
            EnchantOptionField::BedrockEnchantIndex => &mut option.bedrock_enchant_index,
            EnchantOptionField::Level => &mut option.level,
        };
        if *target == value {
            false
        } else {
            *target = value;
            option.changed = true;
            true
        }
    }

    /// Consume the changed marker and return a snapshot of a Java enchanting option.
    pub fn take_enchant_option(&mut self, slot: usize) -> Option<EnchantOptionState> {
        let option = self.enchant_options.get_mut(slot)?;
        if !option.changed {
            return None;
        }
        option.changed = false;
        Some(*option)
    }

    /// Snapshot all Java enchanting options, preserving Java's fixed three-option order.
    pub fn enchant_options(&self) -> &[EnchantOptionState; 3] {
        &self.enchant_options
    }

    pub fn set_enchant_option_data(&mut self, slot: usize, data: EnchantOptionData) {
        if let Some(option) = self.enchant_option_data.get_mut(slot) {
            *option = data;
        }
    }

    pub fn enchant_option_data(&self) -> &[EnchantOptionData; 3] {
        &self.enchant_option_data
    }

    /// Get the Java inventory ID
    pub fn java_id(&self) -> i32 {
        self.java_id
    }

    /// Get the Bedrock inventory ID
    pub fn bedrock_id(&self) -> i32 {
        self.bedrock_id
    }

    /// Set the Bedrock inventory ID
    pub fn set_bedrock_id(&mut self, id: i32) {
        self.bedrock_id = id;
    }

    /// Get the state ID
    pub fn state_id(&self) -> i32 {
        self.state_ids.current
    }

    /// Set the state ID
    pub fn set_state_id(&mut self, state_id: i32) {
        self.state_ids.current = state_id;
    }

    pub fn state_ids_mut(&mut self) -> &mut StateIds {
        &mut self.state_ids
    }

    /// Get the inventory size
    pub fn size(&self) -> usize {
        self.size
    }

    /// Get the container type
    pub fn container_type(&self) -> Option<ContainerType> {
        self.container_type
    }

    /// Get the inventory title
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Get an item at a slot
    pub fn get_item(&self, slot: usize) -> &GeyserItemStack {
        if slot >= self.size {
            tracing::debug!(
                "Tried to get item out of bounds: slot {} in size {}",
                slot,
                self.size
            );
            return &GeyserItemStack::EMPTY;
        }
        &self.items[slot]
    }

    /// Set an item at a slot
    pub fn set_item(&mut self, slot: usize, item: GeyserItemStack) {
        if slot >= self.size {
            tracing::debug!(
                "Tried to set item out of bounds: slot {} in size {}",
                slot,
                self.size
            );
            return;
        }
        if slot == 0 && !item.is_same_item(&self.items[slot]) {
            // Java forgets the recipe chosen in a stonecutter with every other input
            self.stonecutter_button = -1;
        }
        self.items[slot] = item;
    }

    /// Get all items
    pub fn items(&self) -> &[GeyserItemStack] {
        &self.items
    }

    /// Get mutable items
    pub fn items_mut(&mut self) -> &mut [GeyserItemStack] {
        &mut self.items
    }

    /// Get the holder position
    pub fn holder_position(&self) -> (i32, i32, i32) {
        self.holder_position
    }

    /// Set the holder position
    pub fn set_holder_position(&mut self, pos: (i32, i32, i32)) {
        self.holder_position = pos;
    }

    /// Get the holder entity ID
    pub fn holder_id(&self) -> i64 {
        self.holder_id
    }

    /// Set the holder entity ID
    pub fn set_holder_id(&mut self, id: i64) {
        self.holder_id = id;
    }

    /// Check if the inventory is displayed
    pub fn is_displayed(&self) -> bool {
        self.displayed
    }

    /// Set whether the inventory is displayed
    pub fn set_displayed(&mut self, displayed: bool) {
        self.displayed = displayed;
    }

    /// Whether we should send a container close packet when closing
    pub fn should_confirm_container_close(&self) -> bool {
        // Java doesn't know that a book of the player is shown in a lectern
        !self.is_virtual_lectern
    }

    /// Ported from: `CrafterContainer#setSlot`
    pub fn set_crafter_slot(&mut self, slot: i32, enabled: bool) {
        if !(0..9).contains(&slot) {
            tracing::warn!("Crafter slot out of bounds: {slot}");
            return;
        }
        if enabled {
            self.crafter_disabled_slots &= !(1 << slot);
        } else {
            self.crafter_disabled_slots |= 1 << slot;
        }
    }

    pub fn crafter_disabled_slots(&self) -> i16 {
        self.crafter_disabled_slots
    }

    /// Set a container property value
    ///
    /// Properties are used for things like furnace progress, brewing stand fuel, etc.
    pub fn set_property(&mut self, property: i32, value: i32) {
        self.properties.insert(property, value);
    }

    /// Get a container property value
    ///
    /// Returns 0 if the property hasn't been set.
    pub fn get_property(&self, property: i32) -> i32 {
        self.properties.get(&property).copied().unwrap_or(0)
    }

    /// Get all properties
    pub fn properties(&self) -> &HashMap<i32, i32> {
        &self.properties
    }

    /// Clear all properties
    pub fn clear_properties(&mut self) {
        self.properties.clear();
    }

    // ========== Lectern-specific methods ==========
    // These are only meaningful when container_type is Some(ContainerType::Lectern)

    /// Get the current Bedrock page for a lectern (0-indexed)
    ///
    /// Each Bedrock page represents 2 Java pages (like an open book showing left+right pages).
    pub fn lectern_page(&self) -> i32 {
        self.lectern_page.load(Ordering::Acquire)
    }

    /// Set the current Bedrock page for a lectern
    pub fn set_lectern_page(&self, page: i32) {
        self.lectern_page.store(page, Ordering::Release);
    }

    /// Get the maximum Bedrock page accepted for this lectern.
    pub fn lectern_max_pages(&self) -> i32 {
        self.lectern_max_pages.load(Ordering::Acquire)
    }

    /// Set the maximum Bedrock page accepted for this lectern.
    pub fn set_lectern_max_pages(&self, max_pages: i32) {
        self.lectern_max_pages.store(max_pages, Ordering::Release);
    }

    /// Check if this is a virtual lectern (book from player inventory)
    ///
    /// Virtual lecterns don't have a real lectern block - the book comes from
    /// the player's inventory instead.
    pub fn is_virtual_lectern(&self) -> bool {
        self.is_virtual_lectern
    }

    /// Set this as a virtual lectern (book from player inventory)
    pub fn set_virtual_lectern(&mut self, is_virtual: bool) {
        self.is_virtual_lectern = is_virtual;
    }

    /// Check if this inventory is a lectern
    pub fn is_lectern(&self) -> bool {
        self.container_type == Some(ContainerType::Lectern)
    }

    /// Check if using a real block (vs a fake block spawned by Geyser)
    pub fn is_using_real_block(&self) -> bool {
        self.using_real_block
    }

    /// The inventory is shown in the block it belongs to
    pub fn use_real_block(&mut self, identifier: &str) {
        self.using_real_block = true;
        self.is_barrel = identifier == "minecraft:barrel";
        self.is_dropper = identifier == "minecraft:dropper";
    }

    /// Whether the real block backing this inventory is specifically a barrel.
    ///
    /// See [`is_barrel`](Inventory#structfield.is_barrel) field doc for the Java source.
    pub fn is_barrel(&self) -> bool {
        self.is_barrel
    }

    pub fn is_dropper(&self) -> bool {
        self.is_dropper
    }

    /// Get the hash of the book item last processed for this lectern.
    ///
    /// 0 means no book has been received/processed yet.
    /// Based on Java's `LecternContainer#getCurrentBookHash()`.
    pub fn current_book_hash(&self) -> i32 {
        self.current_book_hash.load(Ordering::Acquire)
    }

    /// Set the hash of the book item currently processed for this lectern.
    ///
    /// Based on Java's `LecternContainer#setCurrentBookHash(int)`. Takes `&self`
    /// (interior mutability) since `InventoryTranslator::update_inventory` only
    /// receives a shared reference to the inventory.
    pub fn set_current_book_hash(&self, hash: i32) {
        self.current_book_hash.store(hash, Ordering::Release);
    }
}

impl std::fmt::Debug for Inventory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inventory")
            .field("java_id", &self.java_id)
            .field("bedrock_id", &self.bedrock_id)
            .field("size", &self.size)
            .field("container_type", &self.container_type)
            .field("title", &self.title)
            .field("displayed", &self.displayed)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inventory_creation() {
        let inv = Inventory::new(1, 27, Some(ContainerType::Generic9x3));
        assert_eq!(inv.java_id(), 1);
        assert_eq!(inv.size(), 27);
        assert_eq!(inv.container_type(), Some(ContainerType::Generic9x3));
    }

    #[test]
    fn test_item_get_set() {
        let mut inv = Inventory::new(1, 27, None);
        assert!(inv.get_item(0).is_empty());

        let item = GeyserItemStack::new(1, 64);
        inv.set_item(0, item);
        assert!(!inv.get_item(0).is_empty());
        assert_eq!(inv.get_item(0).java_id(), 1);
        assert_eq!(inv.get_item(0).amount(), 64);
    }

    #[test]
    fn a_stonecutter_forgets_its_recipe_with_another_input() {
        let mut stonecutter = Inventory::new(1, 2, Some(ContainerType::Stonecutter));
        stonecutter.set_item(0, GeyserItemStack::new(1, 5));
        stonecutter.stonecutter_button = 3;
        stonecutter.set_item(0, GeyserItemStack::new(1, 4));
        stonecutter.set_item(1, GeyserItemStack::new(2, 1));
        assert_eq!(stonecutter.stonecutter_button, 3);

        stonecutter.set_item(0, GeyserItemStack::EMPTY);
        assert_eq!(stonecutter.stonecutter_button, -1);
        stonecutter.stonecutter_button = 3;
        stonecutter.set_item(0, GeyserItemStack::new(2, 4));
        assert_eq!(stonecutter.stonecutter_button, -1);
    }

    #[test]
    fn test_bedrock_id_calculation() {
        // ID <= 100 stays the same
        let inv = Inventory::new(50, 27, None);
        assert_eq!(inv.bedrock_id(), 50);

        // ID > 100 wraps
        let inv = Inventory::new(150, 27, None);
        assert_eq!(inv.bedrock_id(), 51);
    }
}
