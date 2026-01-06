//! Container inventory - combination of container slots and player inventory
//!
//! Ported from: org/geysermc/geyser/inventory/Container.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/Container.java

use std::sync::Arc;
use parking_lot::RwLock;

use super::inventory::{ContainerType, Inventory};
use super::item_stack::GeyserItemStack;
use super::player_inventory::PlayerInventory;
use super::slot::{BedrockContainerSlot, ContainerSlotType};

/// A container that includes both container slots and player inventory
///
/// The container slots come first, followed by player inventory slots.
/// Slot mapping:
/// - 0 to (size-1): Container slots
/// - size to (size+35): Player main inventory + hotbar
pub struct Container {
    /// The container's own slots
    inventory: Inventory,
    /// Reference to player inventory (not owned)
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

/// Specialized containers for specific container types

/// Anvil container
pub struct AnvilContainer {
    container: Container,
    /// Rename text from client
    rename_text: Option<String>,
    /// Experience level cost
    level_cost: i32,
}

impl AnvilContainer {
    pub fn new(java_id: i32, title: String) -> Self {
        Self {
            container: Container::new(java_id, 3, ContainerType::Anvil, title),
            rename_text: None,
            level_cost: 0,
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

    pub fn level_cost(&self) -> i32 {
        self.level_cost
    }

    pub fn set_level_cost(&mut self, cost: i32) {
        self.level_cost = cost;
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
pub struct MerchantContainer {
    container: Container,
    /// Trade list
    trades: Vec<MerchantTrade>,
    /// Currently selected trade index
    selected_trade: i32,
    /// Villager level
    villager_level: i32,
    /// Experience
    experience: i32,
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
            trades: Vec::new(),
            selected_trade: -1,
            villager_level: 1,
            experience: 0,
            is_regular_villager: true,
        }
    }

    pub fn container(&self) -> &Container {
        &self.container
    }

    pub fn container_mut(&mut self) -> &mut Container {
        &mut self.container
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

    pub fn experience(&self) -> i32 {
        self.experience
    }

    pub fn set_experience(&mut self, xp: i32) {
        self.experience = xp;
    }

    pub fn is_regular_villager(&self) -> bool {
        self.is_regular_villager
    }

    pub fn set_is_regular_villager(&mut self, is: bool) {
        self.is_regular_villager = is;
    }
}

/// Lectern container
pub struct LecternContainer {
    container: Container,
    /// Current page
    current_page: i32,
    /// Total pages
    total_pages: i32,
    /// Book title
    book_title: Option<String>,
    /// Book author
    book_author: Option<String>,
}

impl LecternContainer {
    pub fn new(java_id: i32, title: String) -> Self {
        Self {
            container: Container::new(java_id, 1, ContainerType::Lectern, title),
            current_page: 0,
            total_pages: 0,
            book_title: None,
            book_author: None,
        }
    }

    pub fn container(&self) -> &Container {
        &self.container
    }

    pub fn container_mut(&mut self) -> &mut Container {
        &mut self.container
    }

    pub fn current_page(&self) -> i32 {
        self.current_page
    }

    pub fn set_current_page(&mut self, page: i32) {
        self.current_page = page;
    }

    pub fn total_pages(&self) -> i32 {
        self.total_pages
    }

    pub fn set_total_pages(&mut self, pages: i32) {
        self.total_pages = pages;
    }

    pub fn book_title(&self) -> Option<&str> {
        self.book_title.as_deref()
    }

    pub fn set_book_title(&mut self, title: Option<String>) {
        self.book_title = title;
    }

    pub fn book_author(&self) -> Option<&str> {
        self.book_author.as_deref()
    }

    pub fn set_book_author(&mut self, author: Option<String>) {
        self.book_author = author;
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

        anvil.set_level_cost(5);
        assert_eq!(anvil.level_cost(), 5);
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
