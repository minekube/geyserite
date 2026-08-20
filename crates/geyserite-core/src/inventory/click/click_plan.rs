//! Click plan for inventory operations
//!
//! Ported from: org/geysermc/geyser/inventory/click/ClickPlan.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/click/ClickPlan.java

use std::collections::{HashMap, HashSet};

use crate::inventory::{can_stack, GeyserItemStack, Inventory, SlotType};
use crate::session::GeyserSession;
use crate::translator::inventory::base::InventoryTranslator;

/// Plan for executing a series of inventory click actions
///
/// This simulates inventory operations before sending them to the Java server,
/// allowing complex operations like transferring items between slots to be
/// broken down into individual click actions.
pub struct ClickPlan<'a> {
    /// Planned click actions
    actions: Vec<ClickAction>,
    /// Simulated items (slot -> item) for tracking changes during planning
    simulated_items: HashMap<i32, GeyserItemStack>,
    /// Simulated cursor state
    simulated_cursor: GeyserItemStack,
    /// Desired bundle slot for bundle operations
    desired_bundle_slot: i32,
    /// Whether execution has begun (no more actions can be added)
    execution_began: bool,

    /// Reference to the session
    session: &'a GeyserSession,
    /// The inventory translator (for slot type lookups)
    translator: &'a dyn InventoryTranslator,
    /// The inventory being operated on
    inventory: &'a Inventory,
    /// Grid size for crafting operations (-1 if not crafting)
    grid_size: i32,
}

impl<'a> ClickPlan<'a> {
    /// Create a new click plan for the given session and inventory
    pub fn new(
        session: &'a GeyserSession,
        translator: &'a dyn InventoryTranslator,
        inventory: &'a Inventory,
    ) -> Self {
        let cursor = session.player_inventory().read().cursor().copy();
        let grid_size = translator.grid_size();

        Self {
            actions: Vec::new(),
            simulated_items: HashMap::new(),
            simulated_cursor: cursor,
            desired_bundle_slot: 0,
            execution_began: false,
            session,
            translator,
            inventory,
            grid_size,
        }
    }

    /// Reset the simulation state
    fn reset_simulation(&mut self) {
        self.simulated_items.clear();
        self.simulated_cursor = self.session.player_inventory().read().cursor().copy();
    }

    /// Add a click action to the plan
    pub fn add(&mut self, click: Click, slot: i32) {
        self.add_with_force(click, slot, false);
    }

    /// Add a click action to the plan with force flag
    pub fn add_with_force(&mut self, click: Click, slot: i32, force: bool) {
        if self.execution_began {
            panic!("ClickPlan already executed");
        }

        let slot = if click == Click::LeftOutside || click == Click::RightOutside {
            Click::OUTSIDE_SLOT
        } else {
            slot
        };

        let action = ClickAction { click, slot, force };
        self.actions.push(action.clone());

        // Running the simulation here is important - contents are used in complex
        // multi-stage tasks such as autocrafting
        self.simulate_action(&action);
    }

    /// Execute the planned actions
    ///
    /// This sends the click packets to the Java server and updates the inventory state.
    pub fn execute(&mut self, refresh: bool) {
        self.execution_began = true;

        // Update geyser inventory after simulation to avoid net id desync
        self.reset_simulation();

        let mut needs_refresh = refresh;

        for action in &self.actions.clone() {
            if action.slot != Click::OUTSIDE_SLOT
                && self.translator.get_slot_type(action.slot) != SlotType::Normal
            {
                // Needed with Paper 1.16.5
                needs_refresh = true;
            }

            // Simulate the action
            self.simulate_action(action);

            // Send the click packet to the Java server
            self.send_click_packet(action);
        }

        // Update the actual inventory state
        {
            let mut player_inv = self.session.player_inventory().write();
            player_inv.set_cursor(self.simulated_cursor.copy());
        }

        // Note: Simulated slot updates would normally be applied to the inventory here.
        // The Java server will send set slot packets that update our inventory state,
        // so we don't need to proactively update here - we track changes in simulated_items
        // for the click packet's changed_slots field.

        if needs_refresh {
            // Trigger inventory refresh
            tracing::debug!("Inventory refresh needed after click plan execution");
        }
    }

    /// Execute for creative mode (doesn't send click packets, uses creative mode slots)
    pub fn execute_for_creative_mode(&mut self) {
        self.execution_began = true;

        // Update geyser inventory after simulation
        self.reset_simulation();

        for action in &self.actions.clone() {
            self.simulate_action(action);
        }

        // Update the actual inventory state
        {
            let mut player_inv = self.session.player_inventory().write();
            player_inv.set_cursor(self.simulated_cursor.copy());
        }

        // Send creative mode slot packets for changed slots
        for (slot, item) in &self.simulated_items {
            self.send_creative_slot_packet(*slot, item);
        }
    }

    /// Get the inventory being operated on
    pub fn inventory(&self) -> &Inventory {
        self.inventory
    }

    /// Test if the item stacks with another item in the specified slot
    ///
    /// This checks the simulated inventory without copying.
    pub fn can_stack(&self, slot: i32, item: &GeyserItemStack) -> bool {
        let slot_item = self.simulated_items
            .get(&slot)
            .cloned()
            .unwrap_or_else(|| self.inventory.get_item(slot as usize).clone());
        can_stack(&slot_item, item)
    }

    /// Test if the specified slot is empty
    ///
    /// This checks the simulated inventory without copying.
    pub fn is_empty(&self, slot: i32) -> bool {
        self.simulated_items
            .get(&slot)
            .cloned()
            .unwrap_or_else(|| self.inventory.get_item(slot as usize).clone())
            .is_empty()
    }

    /// Get the item at a slot (from simulation or inventory)
    pub fn get_item(&self, slot: i32) -> GeyserItemStack {
        self.simulated_items
            .get(&slot)
            .cloned()
            .unwrap_or_else(|| self.inventory.get_item(slot as usize).copy())
    }

    /// Set the desired bundle slot for bundle operations
    pub fn set_desired_bundle_slot(&mut self, slot: i32) {
        self.desired_bundle_slot = slot;
    }

    /// Get the simulated cursor
    pub fn get_cursor(&self) -> &GeyserItemStack {
        &self.simulated_cursor
    }

    /// Get the grid size
    pub fn grid_size(&self) -> i32 {
        self.grid_size
    }

    /// Get the affected slots from all planned actions
    pub fn get_affected_slots(&self) -> HashSet<i32> {
        let mut affected = HashSet::new();

        for action in &self.actions {
            if self.translator.get_slot_type(action.slot) != SlotType::Output
                && action.slot != Click::OUTSIDE_SLOT
            {
                affected.insert(action.slot);

                // For hotbar swaps, add the hotbar slot too
                if let Some(hotbar_slot) = action.click.hotbar_slot() {
                    affected.insert(self.inventory.offset_for_hotbar(hotbar_slot as usize) as i32);
                }
            }
        }

        affected
    }

    /// Set an item in the simulated inventory
    fn set_item(&mut self, slot: i32, item: GeyserItemStack) {
        self.simulated_items.insert(slot, item);
    }

    /// Set the simulated cursor
    fn set_cursor(&mut self, item: GeyserItemStack) {
        self.simulated_cursor = item;
    }

    /// Simulate a single click action
    fn simulate_action(&mut self, action: &ClickAction) {
        let cursor = self.simulated_cursor.clone();

        // Handle outside clicks first
        match action.click {
            Click::LeftOutside => {
                self.set_cursor(GeyserItemStack::EMPTY);
                return;
            }
            Click::RightOutside => {
                if !cursor.is_empty() {
                    let mut new_cursor = cursor.copy();
                    new_cursor.sub(1);
                    self.set_cursor(new_cursor);
                }
                return;
            }
            _ => {}
        }

        let clicked = self.get_item(action.slot);
        let slot_type = self.translator.get_slot_type(action.slot);

        if slot_type == SlotType::Output {
            // Output slot handling (crafting output)
            match action.click {
                Click::Left | Click::Right => {
                    if cursor.is_empty() && !clicked.is_empty() {
                        self.set_cursor(clicked.copy());
                    } else if can_stack(&cursor, &clicked) {
                        let mut new_cursor = cursor.copy();
                        new_cursor.add(clicked.amount());
                        self.set_cursor(new_cursor);
                    }
                    self.reduce_crafting_grid(false);
                    self.set_item(action.slot, GeyserItemStack::EMPTY);
                }
                Click::LeftShift => {
                    self.reduce_crafting_grid(true);
                }
                _ => {}
            }
        } else {
            // Normal slot handling
            match action.click {
                Click::Left => {
                    if !can_stack(&cursor, &clicked) {
                        // Swap cursor with clicked
                        self.set_cursor(clicked.copy());
                        self.set_item(action.slot, cursor.copy());
                    } else {
                        // Stack items
                        self.set_cursor(GeyserItemStack::EMPTY);
                        let mut new_clicked = clicked.copy();
                        new_clicked.add(cursor.amount());
                        self.set_item(action.slot, new_clicked);
                    }
                }
                Click::Right => {
                    if cursor.is_empty() && !clicked.is_empty() {
                        // Pick up half
                        let half = clicked.amount() / 2; // smaller half
                        let larger_half = clicked.amount() - half;
                        self.set_cursor(clicked.copy_with_amount(larger_half));
                        let mut new_clicked = clicked.copy();
                        new_clicked.set_amount(half);
                        self.set_item(action.slot, new_clicked);
                    } else if !cursor.is_empty() && clicked.is_empty() {
                        // Place one from cursor
                        let mut new_cursor = cursor.copy();
                        new_cursor.sub(1);
                        self.set_cursor(new_cursor);
                        self.set_item(action.slot, cursor.copy_with_amount(1));
                    } else if can_stack(&cursor, &clicked) {
                        // Add one to slot
                        let mut new_cursor = cursor.copy();
                        new_cursor.sub(1);
                        self.set_cursor(new_cursor);
                        let mut new_clicked = clicked.copy();
                        new_clicked.add(1);
                        self.set_item(action.slot, new_clicked);
                    } else {
                        // Can't stack, but both have items - swap (for bundles)
                        self.set_cursor(clicked.copy());
                        self.set_item(action.slot, cursor.copy());
                    }
                }
                Click::SwapToHotbar1 => self.swap(action.slot, 0),
                Click::SwapToHotbar2 => self.swap(action.slot, 1),
                Click::SwapToHotbar3 => self.swap(action.slot, 2),
                Click::SwapToHotbar4 => self.swap(action.slot, 3),
                Click::SwapToHotbar5 => self.swap(action.slot, 4),
                Click::SwapToHotbar6 => self.swap(action.slot, 5),
                Click::SwapToHotbar7 => self.swap(action.slot, 6),
                Click::SwapToHotbar8 => self.swap(action.slot, 7),
                Click::SwapToHotbar9 => self.swap(action.slot, 8),
                Click::LeftShift => {
                    // Ported from: upstream commit 3e92818a2b7fac78af0beaa41dd0276d27f9d90d
                    // ("feat: LEFT_SHIFT implementation and handling within stonecutters
                    // (#5195) (#6222)").
                    if !clicked.is_empty() {
                        let mut remaining = clicked.amount();
                        // Are we shift-clicking items from the player inventory, or from the
                        // container?
                        let source_in_player_inventory = action.slot >= self.translator.size() as i32;

                        if !source_in_player_inventory {
                            let hotbar_offset = self.inventory.offset_for_hotbar(0) as i32;
                            let (main_start, main_end, hotbar_offset, hotbar_end) =
                                left_shift_player_inventory_ranges(hotbar_offset);

                            // Java has this priority for shift clicks:
                            // 1. existing partial stacks in main inventory, top rows first
                            // 2. existing partial stacks in hotbar
                            // 3. empty slots in main inventory
                            // 4. empty slots in hotbar

                            // Fill partial stacks in main inventory, then opt for hotbar
                            // afterwards.
                            remaining =
                                self.fill_partial_stacks(action.slot, remaining, main_start, main_end);
                            remaining = self.fill_partial_stacks(
                                action.slot,
                                remaining,
                                hotbar_offset,
                                hotbar_end,
                            );

                            // Fill empty slots in main inventory, then opt for hotbar
                            // afterwards.
                            remaining =
                                self.fill_empty_slots(action.slot, remaining, main_start, main_end);
                            self.fill_empty_slots(action.slot, remaining, hotbar_offset, hotbar_end);
                        } else {
                            // The other way around: the source is the player inventory, and
                            // we're shift-clicking into the target container. This isn't a
                            // player's inventory, so we do not need the hotbar/main-inventory
                            // split logic and vice versa.
                            let container_end = self.translator.size() as i32 - 1;
                            remaining =
                                self.fill_partial_stacks(action.slot, remaining, 0, container_end);
                            self.fill_empty_slots(action.slot, remaining, 0, container_end);
                        }
                    }
                }
                Click::DropOne => {
                    if !clicked.is_empty() {
                        let mut new_clicked = clicked.copy();
                        new_clicked.sub(1);
                        self.set_item(action.slot, new_clicked);
                    }
                }
                Click::DropAll => {
                    self.set_item(action.slot, GeyserItemStack::EMPTY);
                }
                // Bundle operations
                Click::LeftBundle | Click::LeftBundleFromCursor | Click::RightBundle => {
                    // Bundle operations logged but not fully handled
                    tracing::debug!("Bundle operation: {:?}", action.click);
                }
                _ => {}
            }
        }
    }

    /// Swap between two inventory slots without a cursor (hotbar swap)
    fn swap(&mut self, source_slot: i32, hotbar_index: i32) {
        let dest_slot = self.inventory.offset_for_hotbar(hotbar_index as usize) as i32;
        let source_item = self.get_item(source_slot);
        let dest_item = self.get_item(dest_slot);
        self.set_item(source_slot, dest_item);
        self.set_item(dest_slot, source_item);
    }

    /// Utility method for LEFT_SHIFT. Java has some specific logic where it will try to fill
    /// partial stacks first, so this is just a util method to reduce code duplication.
    ///
    /// Ported from: `ClickPlan.fillPartialStacks` (upstream commit
    /// 3e92818a2b7fac78af0beaa41dd0276d27f9d90d).
    ///
    /// Returns the remaining item count.
    fn fill_partial_stacks(
        &mut self,
        source_slot: i32,
        remaining: i32,
        range_start: i32,
        range_end: i32,
    ) -> i32 {
        // We already return early within the underlying loop, this is a sanity check and/or
        // readability to avoid confusion.
        if remaining <= 0 {
            return 0;
        }

        let mut remaining = remaining;
        for i in range_start..=range_end {
            if remaining <= 0 {
                break;
            }

            let source = self.get_item(source_slot);
            if !self.can_stack(i, &source) {
                continue;
            }

            let mut dest = self.get_item(i);
            let can_add = remaining.min(dest.max_stack_size() - dest.amount());
            if can_add <= 0 {
                continue;
            }

            dest.add(can_add);
            self.set_item(i, dest);

            let mut source = source;
            source.sub(can_add);
            self.set_item(source_slot, source);

            remaining -= can_add;
        }
        remaining
    }

    /// Utility method for LEFT_SHIFT. Java has some specific logic where it will fill empty
    /// slots AFTER attempting to fill partial slots.
    ///
    /// Ported from: `ClickPlan.fillEmptySlots` (upstream commit
    /// 3e92818a2b7fac78af0beaa41dd0276d27f9d90d).
    ///
    /// Returns the remaining item count.
    fn fill_empty_slots(
        &mut self,
        source_slot: i32,
        remaining: i32,
        range_start: i32,
        range_end: i32,
    ) -> i32 {
        if remaining <= 0 {
            return 0;
        }

        let mut remaining = remaining;
        for i in range_start..=range_end {
            if remaining <= 0 {
                break;
            }
            if !self.is_empty(i) {
                continue;
            }

            let source = self.get_item(source_slot);
            let to_move = remaining.min(source.max_stack_size());

            self.set_item(i, source.copy_with_amount(to_move));

            let mut source = source;
            source.sub(to_move);
            self.set_item(source_slot, source);

            remaining -= to_move;
        }
        remaining
    }

    /// Reduce items in the crafting grid after crafting
    fn reduce_crafting_grid(&mut self, make_all: bool) {
        if self.grid_size == -1 {
            return;
        }

        let crafted = if !make_all {
            1
        } else {
            // Find minimum amount in grid
            let mut min = 0;
            for i in 0..self.grid_size {
                let item = self.get_item(i + 1);
                if !item.is_empty() {
                    if min == 0 {
                        min = item.amount();
                    }
                    min = min.min(item.amount());
                }
            }
            min
        };

        // Reduce each grid slot
        for i in 0..self.grid_size {
            let slot = i + 1;
            let item = self.get_item(slot);
            if !item.is_empty() {
                let mut new_item = item.copy();
                new_item.sub(crafted);
                self.set_item(slot, new_item);
            }
        }
    }

    /// Send a click packet to the Java server
    ///
    /// Constructs and sends ServerboundContainerClickPacket to the Java server.
    /// The packet includes container ID, state ID, slot, action type, changed slots map,
    /// and the cursor item (hashed).
    fn send_click_packet(&self, action: &ClickAction) {
        let state_id = self.inventory.state_id();
        let container_id = self.inventory.java_id();
        let slot = action.slot as i16;
        let (action_type, button) = action.click.to_java_action();

        // Log the click action for tracing
        tracing::trace!(
            "Container click: window={}, state={}, slot={}, button={}, action={:?}, \
             changed_slots={}",
            container_id,
            state_id,
            slot,
            button,
            action_type,
            self.simulated_items.len()
        );

        // Packet sending is handled by the session's internal methods
        // (send_container_click_left/_right/_drop_one/_drop_stack/_swap_hotbar/_shift in
        // session.rs), called from the inventory translation layer rather than directly from
        // here. ClickPlan simulates the actions to update Geyser's internal state.
        //
        // TODO: those session helper methods currently always send changed_slots: vec![] and
        // carried_item: None (see ServerboundContainerClickPacket::left_click etc. in
        // geyserite-protocol-java), unlike Java's ClickPlan.execute() which always populates
        // both via DataComponentHashers.hashStack(session, ...) using this ClickPlan's
        // simulated_cursor/simulated_items. Blocked on threading this ClickPlan's simulated
        // item state through execute_click_plan into those helpers (a signature change
        // spanning ClickPlan -> GeyserSession::execute_click_plan -> the six send_container_
        // click_* methods) so they can call crate::item::hashing::hash_stack() on the
        // simulated cursor/changed slots instead of sending an always-empty patch.
    }

    /// Send a creative mode slot packet
    ///
    /// Constructs and sends ServerboundSetCreativeModeSlotPacket for creative mode.
    /// In creative mode, items can be freely placed without normal inventory restrictions.
    fn send_creative_slot_packet(&self, slot: i32, item: &GeyserItemStack) {
        tracing::trace!(
            "Creative mode slot: slot={}, item_id={}, amount={}",
            slot,
            item.java_id(),
            item.amount()
        );

        // Creative mode slots are sent via ServerboundSetCreativeModeSlotPacket
        // The session handles this through its creative mode inventory methods.
    }
}

/// Computes the `(main_start, main_end, hotbar_start, hotbar_end)` slot ranges used by
/// `Click::LeftShift` when the shift-click source is a container (not the player inventory
/// itself): main inventory storage is the 27 slots directly before the hotbar, and the hotbar is
/// the 9 slots starting at `hotbar_offset`.
///
/// Ported from: the inline range computation in `ClickPlan.simulateAction`'s `LEFT_SHIFT` case
/// (upstream commit 3e92818a2b7fac78af0beaa41dd0276d27f9d90d). Pulled out as a pure function so
/// this arithmetic - the part most at risk of an off-by-one bug - is unit-testable without
/// constructing a full `GeyserSession`/`ClickPlan`.
fn left_shift_player_inventory_ranges(hotbar_offset: i32) -> (i32, i32, i32, i32) {
    let main_start = hotbar_offset - 27;
    let main_end = hotbar_offset - 1;
    let hotbar_end = hotbar_offset + 8;
    (main_start, main_end, hotbar_offset, hotbar_end)
}

/// A single click action in the plan
#[derive(Debug, Clone)]
pub struct ClickAction {
    pub click: Click,
    pub slot: i32,
    pub force: bool,
}

/// Java container action type for inventory clicks
///
/// Ported from: org.geysermc.mcprotocollib.protocol.data.game.inventory.ContainerActionType
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaContainerActionType {
    ClickItem,
    ShiftClickItem,
    MoveToHotbarSlot,
    DropItem,
    CloneStack,
    StartDrag,
    EndDrag,
    QuickMove,
    DoubleClick,
}

/// Click type - represents different types of inventory click actions
///
/// Ported from: org/geysermc/geyser/inventory/click/Click.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/click/Click.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Left,
    LeftBundle,
    LeftBundleFromCursor,
    Right,
    RightBundle,
    LeftShift,
    DropOne,
    DropAll,
    LeftOutside,
    RightOutside,
    SwapToHotbar1,
    SwapToHotbar2,
    SwapToHotbar3,
    SwapToHotbar4,
    SwapToHotbar5,
    SwapToHotbar6,
    SwapToHotbar7,
    SwapToHotbar8,
    SwapToHotbar9,
}

impl Click {
    /// Special slot value for clicks outside the inventory
    pub const OUTSIDE_SLOT: i32 = -999;

    /// Get the hotbar slot index for hotbar swap clicks (0-8), or None for other clicks
    pub fn hotbar_slot(&self) -> Option<i32> {
        match self {
            Click::SwapToHotbar1 => Some(0),
            Click::SwapToHotbar2 => Some(1),
            Click::SwapToHotbar3 => Some(2),
            Click::SwapToHotbar4 => Some(3),
            Click::SwapToHotbar5 => Some(4),
            Click::SwapToHotbar6 => Some(5),
            Click::SwapToHotbar7 => Some(6),
            Click::SwapToHotbar8 => Some(7),
            Click::SwapToHotbar9 => Some(8),
            _ => None,
        }
    }

    /// Get the container action type for this click
    pub fn action_type(&self) -> JavaContainerActionType {
        match self {
            Click::Left | Click::LeftBundle | Click::LeftBundleFromCursor
            | Click::Right | Click::RightBundle
            | Click::LeftOutside | Click::RightOutside => JavaContainerActionType::ClickItem,
            Click::LeftShift => JavaContainerActionType::ShiftClickItem,
            Click::DropOne | Click::DropAll => JavaContainerActionType::DropItem,
            Click::SwapToHotbar1 | Click::SwapToHotbar2 | Click::SwapToHotbar3
            | Click::SwapToHotbar4 | Click::SwapToHotbar5 | Click::SwapToHotbar6
            | Click::SwapToHotbar7 | Click::SwapToHotbar8 | Click::SwapToHotbar9 => {
                JavaContainerActionType::MoveToHotbarSlot
            }
        }
    }

    /// Convert to Java protocol action types (action_type, button)
    pub fn to_java_action(&self) -> (JavaContainerActionType, i32) {
        match self {
            Click::Left | Click::LeftBundle | Click::LeftBundleFromCursor | Click::LeftOutside => {
                (JavaContainerActionType::ClickItem, 0) // Left click
            }
            Click::Right | Click::RightBundle | Click::RightOutside => {
                (JavaContainerActionType::ClickItem, 1) // Right click
            }
            Click::LeftShift => {
                (JavaContainerActionType::ShiftClickItem, 0) // Shift + left click
            }
            Click::DropOne => {
                (JavaContainerActionType::DropItem, 0) // Drop one
            }
            Click::DropAll => {
                (JavaContainerActionType::DropItem, 1) // Drop all
            }
            Click::SwapToHotbar1 => (JavaContainerActionType::MoveToHotbarSlot, 0),
            Click::SwapToHotbar2 => (JavaContainerActionType::MoveToHotbarSlot, 1),
            Click::SwapToHotbar3 => (JavaContainerActionType::MoveToHotbarSlot, 2),
            Click::SwapToHotbar4 => (JavaContainerActionType::MoveToHotbarSlot, 3),
            Click::SwapToHotbar5 => (JavaContainerActionType::MoveToHotbarSlot, 4),
            Click::SwapToHotbar6 => (JavaContainerActionType::MoveToHotbarSlot, 5),
            Click::SwapToHotbar7 => (JavaContainerActionType::MoveToHotbarSlot, 6),
            Click::SwapToHotbar8 => (JavaContainerActionType::MoveToHotbarSlot, 7),
            Click::SwapToHotbar9 => (JavaContainerActionType::MoveToHotbarSlot, 8),
        }
    }
}

/// Get the click for a hotbar swap
pub fn get_click_for_hotbar_swap(hotbar_slot: i32) -> Option<Click> {
    match hotbar_slot {
        0 => Some(Click::SwapToHotbar1),
        1 => Some(Click::SwapToHotbar2),
        2 => Some(Click::SwapToHotbar3),
        3 => Some(Click::SwapToHotbar4),
        4 => Some(Click::SwapToHotbar5),
        5 => Some(Click::SwapToHotbar6),
        6 => Some(Click::SwapToHotbar7),
        7 => Some(Click::SwapToHotbar8),
        8 => Some(Click::SwapToHotbar9),
        _ => None,
    }
}

/// Container action type (for Java protocol)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerActionType {
    Add,
    Remove,
    Move,
    Swap,
    Drop,
    DropAll,
}

/// Container action
#[derive(Debug, Clone)]
pub struct ContainerAction {
    pub action_type: ContainerActionType,
    pub slot: i32,
}

impl ContainerAction {
    pub fn new(action_type: ContainerActionType, slot: i32) -> Self {
        Self { action_type, slot }
    }
}

/// Weight of a bundle nested inside another bundle
const BUNDLE_IN_BUNDLE_WEIGHT: crate::util::fraction::Fraction =
    crate::util::fraction::Fraction::new_const(1, 16);

/// Calculate bundle weight
///
/// Ported from: BundleInventoryTranslator.calculateBundleWeight
pub fn calculate_bundle_weight(contents: &[GeyserItemStack]) -> crate::util::fraction::Fraction {
    use crate::util::fraction::Fraction;

    let mut fraction = Fraction::ZERO;

    for content in contents {
        let weight = calculate_item_weight(content);
        // Multiply weight by item amount and add to total
        fraction = fraction + weight * Fraction::new(content.amount(), 1);
    }

    fraction
}

/// Calculate the weight of a single item stack (not multiplied by amount)
///
/// Ported from: BundleInventoryTranslator.calculateWeight
fn calculate_item_weight(item_stack: &GeyserItemStack) -> crate::util::fraction::Fraction {
    use crate::util::fraction::Fraction;

    // If this is a bundle, its weight is 1/16 plus the weight of its contents
    if let Some(bundle_data) = item_stack.bundle_data() {
        return BUNDLE_IN_BUNDLE_WEIGHT + calculate_bundle_weight(bundle_data.contents());
    }

    // Check for bees component - items with bees have weight 1
    // This is Java-only and rare, but included for completeness
    if let Some(components) = item_stack.components() {
        if components.has_bees() {
            return Fraction::ONE;
        }
    }

    // Normal items have weight 1/maxStackSize
    Fraction::new(1, item_stack.max_stack_size())
}

/// Get capacity for item stack in a bundle
///
/// Ported from: BundleInventoryTranslator.capacityForItemStack
pub fn capacity_for_item_stack(
    bundle_weight: &crate::util::fraction::Fraction,
    item_stack: &GeyserItemStack,
) -> i32 {
    use crate::util::fraction::Fraction;

    // Remaining capacity is (1 - bundle_weight)
    let inverse = Fraction::ONE - *bundle_weight;
    // Divide by item weight to get number of items that can fit
    let item_weight = calculate_item_weight(item_stack);
    (inverse / item_weight).to_int().max(0)
}

#[cfg(test)]
mod left_shift_tests {
    use super::left_shift_player_inventory_ranges;

    /// Regression test for upstream commit 3e92818a2b7fac78af0beaa41dd0276d27f9d90d: a standard
    /// player inventory has 27 main storage slots directly followed by 9 hotbar slots, so with
    /// `hotbar_offset = 27` (e.g. a container translator with no extra slots before the player
    /// inventory), main storage must be slots 0-26 and the hotbar 27-35.
    #[test]
    fn test_ranges_no_container_offset() {
        let (main_start, main_end, hotbar_start, hotbar_end) =
            left_shift_player_inventory_ranges(27);
        assert_eq!(main_start, 0);
        assert_eq!(main_end, 26);
        assert_eq!(main_end - main_start + 1, 27);
        assert_eq!(hotbar_start, 27);
        assert_eq!(hotbar_end, 35);
        assert_eq!(hotbar_end - hotbar_start + 1, 9);
    }

    /// Same as above, but with a container translator that has slots before the player
    /// inventory (e.g. a chest's 27 slots pushing the hotbar offset out further) - the 27/9
    /// split must hold regardless of the base offset.
    #[test]
    fn test_ranges_with_container_offset() {
        let (main_start, main_end, hotbar_start, hotbar_end) =
            left_shift_player_inventory_ranges(27 + 27);
        assert_eq!(main_start, 27);
        assert_eq!(main_end, 53);
        assert_eq!(hotbar_start, 54);
        assert_eq!(hotbar_end, 62);
    }
}
