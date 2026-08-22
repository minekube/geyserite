//! Container inventory - combination of container slots and player inventory
//!
//! Ported from: org/geysermc/geyser/inventory/Container.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/Container.java

use super::inventory::{ContainerType, Inventory};
use super::item_stack::GeyserItemStack;
use super::player_inventory::PlayerInventory;

/// A container that includes both container slots and player inventory
///
/// The container slots come first, followed by player inventory slots.
/// Slot mapping:
/// - 0 to (size-1): Container slots
/// - size to (size+35): Player main inventory + hotbar
pub struct Container {
    /// The container's own slots
    inventory: Inventory,
    /// Offset where player inventory slots start in the container's slot mapping
    /// Used by InventoryTranslator.javaSlotToBedrock() for combined views.
    #[allow(dead_code)]
    player_inventory_offset: usize,
    /// Container size (excluding player inventory)
    container_size: usize,
    /// Whether using a real block
    using_real_block: bool,
}

impl Container {
    /// Player inventory size constant
    pub const PLAYER_INVENTORY_SIZE: usize = 36;
    /// Player inventory offset in Java slots
    pub const PLAYER_INVENTORY_OFFSET: usize = 9;

    /// Create a new container
    pub fn new(
        java_id: i32,
        size: usize,
        container_type: ContainerType,
        title: String,
    ) -> Self {
        Self {
            inventory: Inventory::with_title(java_id, size, Some(container_type), title),
            player_inventory_offset: size,
            container_size: size,
            using_real_block: false,
        }
    }

    /// Get the Java inventory ID
    pub fn java_id(&self) -> i32 {
        self.inventory.java_id()
    }

    /// Get the Bedrock inventory ID
    pub fn bedrock_id(&self) -> i32 {
        self.inventory.bedrock_id()
    }

    /// Set the Bedrock inventory ID
    pub fn set_bedrock_id(&mut self, id: i32) {
        self.inventory.set_bedrock_id(id);
    }

    /// Get the container size (excluding player inventory)
    pub fn container_size(&self) -> usize {
        self.container_size
    }

    /// Get the total size (including player inventory)
    pub fn total_size(&self) -> usize {
        self.container_size + Self::PLAYER_INVENTORY_SIZE
    }

    /// Get the container type
    pub fn container_type(&self) -> Option<ContainerType> {
        self.inventory.container_type()
    }

    /// Get the title
    pub fn title(&self) -> &str {
        self.inventory.title()
    }

    /// Get a container item (not player inventory)
    pub fn get_container_item(&self, slot: usize) -> &GeyserItemStack {
        self.inventory.get_item(slot)
    }

    /// Set a container item (not player inventory)
    pub fn set_container_item(&mut self, slot: usize, item: GeyserItemStack) {
        if slot < self.container_size {
            self.inventory.set_item(slot, item);
        }
    }

    /// Get the container items
    pub fn container_items(&self) -> &[GeyserItemStack] {
        self.inventory.items()
    }

    /// Get mutable container items
    pub fn container_items_mut(&mut self) -> &mut [GeyserItemStack] {
        self.inventory.items_mut()
    }

    /// Check if using a real block
    pub fn is_using_real_block(&self) -> bool {
        self.using_real_block
    }

    /// Set whether using a real block
    pub fn set_using_real_block(&mut self, using: bool) {
        self.using_real_block = using;
    }

    /// Get the holder position
    pub fn holder_position(&self) -> (i32, i32, i32) {
        self.inventory.holder_position()
    }

    /// Set the holder position
    pub fn set_holder_position(&mut self, pos: (i32, i32, i32)) {
        self.inventory.set_holder_position(pos);
    }

    /// Get the holder entity ID
    pub fn holder_id(&self) -> i64 {
        self.inventory.holder_id()
    }

    /// Set the holder entity ID
    pub fn set_holder_id(&mut self, id: i64) {
        self.inventory.set_holder_id(id);
    }

    /// Check if displayed
    pub fn is_displayed(&self) -> bool {
        self.inventory.is_displayed()
    }

    /// Set displayed
    pub fn set_displayed(&mut self, displayed: bool) {
        self.inventory.set_displayed(displayed);
    }

    /// Get the state ID
    pub fn state_id(&self) -> i32 {
        self.inventory.state_id()
    }

    /// Set the state ID
    pub fn set_state_id(&mut self, state_id: i32) {
        self.inventory.set_state_id(state_id);
    }

    /// Get the offset for a hotbar slot (0-8)
    pub fn offset_for_hotbar(&self, slot: usize) -> usize {
        // Player hotbar in container context
        // Player hotbar is at 36-44 in player inv, but offset by container size here
        PlayerInventory::HOTBAR_START - Self::PLAYER_INVENTORY_OFFSET + self.container_size + slot
    }
}

impl std::fmt::Debug for Container {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Container")
            .field("java_id", &self.java_id())
            .field("container_size", &self.container_size)
            .field("container_type", &self.container_type())
            .field("title", &self.title())
            .field("using_real_block", &self.using_real_block)
            .finish()
    }
}

// Specialized containers for specific container types

/// Anvil container
///
/// Ported from: org/geysermc/geyser/inventory/AnvilContainer.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/AnvilContainer.java
pub struct AnvilContainer {
    container: Container,
    /// Rename text from client (Java's `newName`)
    rename_text: Option<String>,
    /// Level cost received as a window property from Java (Java's `javaLevelCost`)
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

impl AnvilContainer {
    pub fn new(java_id: i32, title: String) -> Self {
        Self {
            container: Container::new(java_id, 3, ContainerType::Anvil, title),
            rename_text: None,
            java_level_cost: 0,
            use_java_level_cost: false,
            last_input: GeyserItemStack::EMPTY,
            last_material: GeyserItemStack::EMPTY,
            last_target_slot: -1,
        }
    }

    pub fn container(&self) -> &Container {
        &self.container
    }

    pub fn container_mut(&mut self) -> &mut Container {
        &mut self.container
    }

    pub fn rename_text(&self) -> Option<&str> {
        self.rename_text.as_deref()
    }

    pub fn set_rename_text(&mut self, text: Option<String>) {
        self.rename_text = text;
    }

    pub fn java_level_cost(&self) -> i32 {
        self.java_level_cost
    }

    pub fn set_java_level_cost(&mut self, cost: i32) {
        self.java_level_cost = cost;
    }

    pub fn use_java_level_cost(&self) -> bool {
        self.use_java_level_cost
    }

    pub fn set_use_java_level_cost(&mut self, use_it: bool) {
        self.use_java_level_cost = use_it;
    }

    pub fn last_input(&self) -> &GeyserItemStack {
        &self.last_input
    }

    pub fn set_last_input(&mut self, item: GeyserItemStack) {
        self.last_input = item;
    }

    pub fn last_material(&self) -> &GeyserItemStack {
        &self.last_material
    }

    pub fn set_last_material(&mut self, item: GeyserItemStack) {
        self.last_material = item;
    }

    pub fn last_target_slot(&self) -> i32 {
        self.last_target_slot
    }

    pub fn set_last_target_slot(&mut self, slot: i32) {
        self.last_target_slot = slot;
    }

    /// The input item (Java slot 0).
    ///
    /// Ported from: `AnvilContainer.getInput()`.
    pub fn input(&self) -> &GeyserItemStack {
        self.container.inventory.get_item(0)
    }

    /// The material item (Java slot 1).
    ///
    /// Ported from: `AnvilContainer.getMaterial()`.
    pub fn material(&self) -> &GeyserItemStack {
        self.container.inventory.get_item(1)
    }

    /// The result item (Java slot 2).
    ///
    /// Ported from: `AnvilContainer.getResult()`.
    pub fn result(&self) -> &GeyserItemStack {
        self.container.inventory.get_item(2)
    }

    /// Check and process a rename from the Bedrock client
    ///
    /// Ported from: AnvilContainer.checkForRename() in Java Geyser.
    ///
    /// This method:
    /// 1. Stores the rename text
    /// 2. Compares with the input item's original name
    /// 3. Sends the appropriate rename packet to Java server
    /// 4. Returns the corrected rename text for the Bedrock client
    ///
    /// # Arguments
    /// * `session` - The session (for sending packets and getting locale)
    /// * `rename` - The new name from the Bedrock client
    ///
    /// # Returns
    /// The corrected rename text to send back to Bedrock
    pub fn check_for_rename(&mut self, rename: &str) -> String {
        use crate::translator::text::MessageTranslator;

        // Store the new name
        self.rename_text = Some(rename.to_string());

        // Get the input item (slot 0) to check original name
        let input_item = self.container.inventory.get_item(0);

        // Get the original item name (from custom_name component)
        // Compare plain text versions to ignore formatting differences
        let original_name = input_item
            .custom_name()
            .map(|name| MessageTranslator::convert_to_plain_text(name))
            .unwrap_or_default();

        let plain_new_name = MessageTranslator::convert_incoming_to_plain_text(rename);

        // Note: The ServerboundRenameItemPacket is sent from the filter_text translator,
        // which calls this method and then sends the packet. This method just processes
        // the text and determines the correct rename string to send back to Bedrock.

        let corrected = if original_name != plain_new_name {
            // Different name - use plain text version
            plain_new_name
        } else {
            // Same name - restore original formatting
            input_item
                .custom_name()
                .map(|s| s.to_string())
                .unwrap_or_else(|| rename.to_string())
        };

        // Matches Java: renaming invalidates any level cost already received as a window
        // property, since the cost calculation now includes the rename.
        self.use_java_level_cost = false;
        corrected
    }
}

/// Enchanting container
pub struct EnchantingContainer {
    container: Container,
    /// Enchantment slot data
    enchant_options: [EnchantOption; 3],
}

/// Enchantment option data
#[derive(Debug, Clone, Default)]
pub struct EnchantOption {
    pub xp_cost: i32,
    pub enchantment_id: i32,
    pub enchantment_level: i32,
}

impl EnchantingContainer {
    pub fn new(java_id: i32, title: String) -> Self {
        Self {
            container: Container::new(java_id, 2, ContainerType::Enchantment, title),
            enchant_options: Default::default(),
        }
    }

    pub fn container(&self) -> &Container {
        &self.container
    }

    pub fn container_mut(&mut self) -> &mut Container {
        &mut self.container
    }

    pub fn enchant_options(&self) -> &[EnchantOption; 3] {
        &self.enchant_options
    }

    pub fn set_enchant_option(&mut self, index: usize, option: EnchantOption) {
        if index < 3 {
            self.enchant_options[index] = option;
        }
    }
}

/// Beacon container
pub struct BeaconContainer {
    container: Container,
    /// Primary effect
    primary_effect: Option<i32>,
    /// Secondary effect
    secondary_effect: Option<i32>,
}

impl BeaconContainer {
    pub fn new(java_id: i32, title: String) -> Self {
        Self {
            container: Container::new(java_id, 1, ContainerType::Beacon, title),
            primary_effect: None,
            secondary_effect: None,
        }
    }

    pub fn container(&self) -> &Container {
        &self.container
    }

    pub fn container_mut(&mut self) -> &mut Container {
        &mut self.container
    }

    pub fn primary_effect(&self) -> Option<i32> {
        self.primary_effect
    }

    pub fn set_primary_effect(&mut self, effect: Option<i32>) {
        self.primary_effect = effect;
    }

    pub fn secondary_effect(&self) -> Option<i32> {
        self.secondary_effect
    }

    pub fn set_secondary_effect(&mut self, effect: Option<i32>) {
        self.secondary_effect = effect;
    }
}

/// Merchant/Villager container
///
/// Ported from: org/geysermc/geyser/inventory/MerchantContainer.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/MerchantContainer.java
pub struct MerchantContainer {
    container: Container,
    /// The villager entity ID (for updating metadata)
    villager_entity_id: Option<i64>,
    /// Trade list (from VillagerTrade in Java)
    trades: Vec<MerchantTrade>,
    /// Currently selected trade index
    selected_trade: i32,
    /// Villager level
    villager_level: i32,
    /// Total trade experience accumulated
    trade_experience: i32,
    /// Whether it's a regular villager
    is_regular_villager: bool,
}

/// A single trade offer
#[derive(Debug, Clone)]
pub struct MerchantTrade {
    pub input1: GeyserItemStack,
    pub input2: GeyserItemStack,
    pub output: GeyserItemStack,
    pub uses: i32,
    pub max_uses: i32,
    pub xp: i32,
    pub price_multiplier: f32,
    pub demand: i32,
}

impl MerchantContainer {
    pub fn new(java_id: i32, title: String) -> Self {
        Self {
            container: Container::new(java_id, 3, ContainerType::Merchant, title),
            villager_entity_id: None,
            trades: Vec::new(),
            selected_trade: -1,
            villager_level: 1,
            trade_experience: 0,
            is_regular_villager: true,
        }
    }

    pub fn container(&self) -> &Container {
        &self.container
    }

    pub fn container_mut(&mut self) -> &mut Container {
        &mut self.container
    }

    pub fn villager_entity_id(&self) -> Option<i64> {
        self.villager_entity_id
    }

    pub fn set_villager_entity_id(&mut self, id: Option<i64>) {
        self.villager_entity_id = id;
    }

    pub fn trades(&self) -> &[MerchantTrade] {
        &self.trades
    }

    pub fn set_trades(&mut self, trades: Vec<MerchantTrade>) {
        self.trades = trades;
    }

    pub fn selected_trade(&self) -> i32 {
        self.selected_trade
    }

    pub fn set_selected_trade(&mut self, index: i32) {
        self.selected_trade = index;
    }

    pub fn villager_level(&self) -> i32 {
        self.villager_level
    }

    pub fn set_villager_level(&mut self, level: i32) {
        self.villager_level = level;
    }

    pub fn trade_experience(&self) -> i32 {
        self.trade_experience
    }

    pub fn set_trade_experience(&mut self, xp: i32) {
        self.trade_experience = xp;
    }

    pub fn is_regular_villager(&self) -> bool {
        self.is_regular_villager
    }

    pub fn set_is_regular_villager(&mut self, is: bool) {
        self.is_regular_villager = is;
    }

    /// Called when a trade is selected, updates the output item and experience
    ///
    /// Ported from Java's MerchantContainer.onTradeSelected()
    pub fn on_trade_selected(&mut self, slot: usize) {
        if slot < self.trades.len() {
            let trade = &self.trades[slot];
            // Update the output slot (slot 2) with the trade result
            self.container.inventory.set_item(2, trade.output.clone());
            // Accumulate trade experience
            self.trade_experience += trade.xp;
        }
    }
}

/// Lectern container
///
/// Ported from: org/geysermc/geyser/inventory/LecternContainer.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/LecternContainer.java
pub struct LecternContainer {
    container: Container,
    /// Current Bedrock page (0-indexed)
    current_bedrock_page: i32,
    /// Maximum Bedrock page accepted for the current book.
    max_pages: i32,
    /// Block entity NBT tag for the lectern
    block_entity_tag: Option<nbtx::Value>,
    /// Whether the book is from the player's inventory (virtual lectern)
    /// rather than an actual lectern block in the world
    is_book_in_player_inventory: bool,
}

impl LecternContainer {
    pub fn new(java_id: i32, title: String) -> Self {
        Self {
            container: Container::new(java_id, 1, ContainerType::Lectern, title),
            current_bedrock_page: 0,
            max_pages: 50,
            block_entity_tag: None,
            is_book_in_player_inventory: false,
        }
    }

    pub fn container(&self) -> &Container {
        &self.container
    }

    pub fn container_mut(&mut self) -> &mut Container {
        &mut self.container
    }

    /// Get the current Bedrock page (0-indexed)
    pub fn current_bedrock_page(&self) -> i32 {
        self.current_bedrock_page
    }

    /// Set the current Bedrock page
    pub fn set_current_bedrock_page(&mut self, page: i32) {
        self.current_bedrock_page = page;
    }

    /// Get the maximum Bedrock page accepted for the current book.
    pub fn max_pages(&self) -> i32 {
        self.max_pages
    }

    /// Set the maximum Bedrock page accepted for the current book.
    pub fn set_max_pages(&mut self, max_pages: i32) {
        self.max_pages = max_pages;
    }

    /// Get the block entity tag
    pub fn block_entity_tag(&self) -> Option<&nbtx::Value> {
        self.block_entity_tag.as_ref()
    }

    /// Set the block entity tag
    pub fn set_block_entity_tag(&mut self, tag: Option<nbtx::Value>) {
        self.block_entity_tag = tag;
    }

    /// Check if the book is from the player's inventory (virtual lectern)
    pub fn is_book_in_player_inventory(&self) -> bool {
        self.is_book_in_player_inventory
    }

    /// Set the virtual lectern book from player's inventory
    ///
    /// This is used ONLY once to set the book of a fake lectern in JavaOpenBookTranslator.
    /// The book comes from the player's inventory rather than an actual lectern block.
    pub fn set_virtual_lectern_book(&mut self, book: GeyserItemStack) {
        self.is_book_in_player_inventory = true;
        self.container.set_container_item(0, book);
    }

    /// Whether to send a Java container close packet
    ///
    /// Virtual lecterns (from player inventory) don't need close confirmation
    /// since there's no actual lectern block involved.
    pub fn should_confirm_container_close(&self) -> bool {
        !self.is_book_in_player_inventory
    }
}

/// Cartography table container
///
/// Ported from: CartographyContainer.java
pub struct CartographyContainer {
    /// Base container
    container: Container,
}

impl CartographyContainer {
    /// Cartography table slot count (input, additional, output)
    pub const SIZE: usize = 3;

    /// Create a new cartography container
    pub fn new(java_id: i32, title: String) -> Self {
        Self {
            container: Container::new(java_id, Self::SIZE, ContainerType::Cartography, title),
        }
    }

    /// Get the base container
    pub fn container(&self) -> &Container {
        &self.container
    }

    /// Get mutable base container
    pub fn container_mut(&mut self) -> &mut Container {
        &mut self.container
    }
}

/// Generic 9x3 container (barrels, chests with 3 rows)
///
/// Ported from: Generic9X3Container.java
pub struct Generic9X3Container {
    /// Base container
    container: Container,
    /// Whether this is a barrel (affects slot type mapping)
    is_barrel: bool,
}

impl Generic9X3Container {
    /// 9x3 container size
    pub const SIZE: usize = 27;

    /// Create a new 9x3 container
    pub fn new(java_id: i32, title: String, container_type: ContainerType) -> Self {
        Self {
            container: Container::new(java_id, Self::SIZE, container_type, title),
            is_barrel: false,
        }
    }

    /// Get the base container
    pub fn container(&self) -> &Container {
        &self.container
    }

    /// Get mutable base container
    pub fn container_mut(&mut self) -> &mut Container {
        &mut self.container
    }

    /// Check if this is a barrel container
    pub fn is_barrel(&self) -> bool {
        self.is_barrel
    }

    /// Set barrel mode
    pub fn set_is_barrel(&mut self, is_barrel: bool) {
        self.is_barrel = is_barrel;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_container_creation() {
        let container = Container::new(1, 27, ContainerType::Generic9x3, "Chest".to_string());
        assert_eq!(container.java_id(), 1);
        assert_eq!(container.container_size(), 27);
        assert_eq!(container.total_size(), 27 + 36);
        assert_eq!(container.title(), "Chest");
    }

    #[test]
    fn test_container_item_access() {
        let mut container = Container::new(1, 9, ContainerType::Generic9x1, "Test".to_string());

        let item = GeyserItemStack::new(1, 64);
        container.set_container_item(0, item);

        assert!(!container.get_container_item(0).is_empty());
        assert_eq!(container.get_container_item(0).java_id(), 1);
    }

    #[test]
    fn test_anvil_container() {
        let mut anvil = AnvilContainer::new(1, "Anvil".to_string());
        assert_eq!(anvil.container().container_size(), 3);

        anvil.set_rename_text(Some("Test Name".to_string()));
        assert_eq!(anvil.rename_text(), Some("Test Name"));

        anvil.set_java_level_cost(5);
        assert_eq!(anvil.java_level_cost(), 5);
    }

    #[test]
    fn test_merchant_container() {
        let mut merchant = MerchantContainer::new(1, "Villager".to_string());
        assert_eq!(merchant.container().container_size(), 3);

        merchant.set_villager_level(3);
        assert_eq!(merchant.villager_level(), 3);

        merchant.set_selected_trade(0);
        assert_eq!(merchant.selected_trade(), 0);
    }
}
