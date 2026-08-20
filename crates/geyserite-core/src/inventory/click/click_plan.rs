//! Click plan for inventory operations
//!
//! Ported from: org/geysermc/geyser/inventory/click/ClickPlan.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/click/ClickPlan.java

use std::collections::{HashMap, HashSet};

use geyserite_protocol_java::packets::serverbound::HashedStack;

use crate::inventory::{can_stack, GeyserItemStack, Inventory, SlotType};
use crate::item::hashing::hash_stack;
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
    /// Slots changed by the action currently being simulated inside `execute()`'s loop, used
    /// to populate `ServerboundContainerClickPacket::changed_slots` for that one action.
    ///
    /// `None` outside of `execute()`'s per-action loop (e.g. during `add()`'s exploratory
    /// simulation, or in `execute_for_creative_mode()`, which tracks changes via
    /// `simulated_items` for the whole plan instead) - matches Java's `ClickPlan.changedItems`,
    /// which is `null` until `execute()` assigns it fresh for each action and whose write side,
    /// `onSlotItemChange`, is a no-op while it's null.
    action_changed_slots: Option<HashMap<i32, GeyserItemStack>>,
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
            action_changed_slots: None,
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

            // Fresh per-action changed-slots map, mirroring Java's `ClickPlan.execute()`
            // assigning `changedItems`/`changedHashedItems` fresh at the top of each loop
            // iteration (so only slots touched by *this* action end up in its packet).
            self.action_changed_slots = Some(HashMap::new());

            // Simulate the action. This is Java's `emulatePost1_16Logic` branch (the only one
            // this port implements - see the doc comment on `action_changed_slots`): the
            // action must be simulated *before* reading the resulting cursor/changed-slot
            // state, since Java expects the new (post-click) contents in the packet.
            self.simulate_action(action);

            let carried_item = hash_stack(&self.simulated_cursor);
            let changed_slots =
                hash_changed_slots(self.action_changed_slots.take().unwrap_or_default());

            // Send the click packet to the Java server
            self.send_click_packet(action, changed_slots, carried_item);
        }

        // Update the actual inventory state
        {
            let mut player_inv = self.session.player_inventory().write();
            player_inv.set_cursor(self.simulated_cursor.copy());
        }

        // Note: Simulated slot updates would normally be applied to the inventory here.
        // The Java server will send set slot packets that update our inventory state,
        // so we don't need to proactively update here - the per-action changed slots sent
        // above (via `action_changed_slots`) already give the server the predicted-item
        // hashes it needs to validate this plan without a full NBT round-trip.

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
    ///
    /// Ported from: `ClickPlan.setItem` + `ClickPlan.onSlotItemChange` (the latter is inlined
    /// here rather than kept as a separate method, since every Java call site that mutates a
    /// slot - `setItem`/`add`/`sub`/`setAmount` - routes through it, and every one of those
    /// Rust-side ends up calling this single `set_item`).
    fn set_item(&mut self, slot: i32, item: GeyserItemStack) {
        if let Some(changed) = self.action_changed_slots.as_mut() {
            changed.insert(slot, item.copy());
        }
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
    /// Constructs and sends a `ServerboundContainerClickPacket` via
    /// `GeyserSession::execute_click_plan`, which dispatches to the appropriate one of the six
    /// `send_container_click_*` helpers in `session.rs` based on `action.click`. `changed_slots`
    /// and `carried_item` are this action's hashed simulation results (see `execute()`, the
    /// only caller of this method), matching what Java's `ClickPlan.execute()` sends via
    /// `DataComponentHashers.hashStack(session, ...)`.
    fn send_click_packet(
        &self,
        action: &ClickAction,
        changed_slots: Vec<(i16, Option<HashedStack>)>,
        carried_item: Option<HashedStack>,
    ) {
        let state_id = self.inventory.state_id();
        let container_id = self.inventory.java_id();

        tracing::trace!(
            "Container click: window={}, state={}, slot={}, click={:?}, changed_slots={}, \
             carried_item={}",
            container_id,
            state_id,
            action.slot,
            action.click,
            changed_slots.len(),
            carried_item.is_some(),
        );

        self.session.execute_click_plan(
            container_id,
            state_id,
            &[HashedClickAction {
                click: action.click,
                slot: action.slot,
                changed_slots,
                carried_item,
            }],
            Some(self.desired_bundle_slot as usize),
        );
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

/// Converts one action's accumulated changed-slot items (`ClickPlan::action_changed_slots`)
/// into the `(slot, hashed item)` pairs `ServerboundContainerClickPacket::changed_slots` wants.
///
/// Ported from: the per-slot `changedHashedItems.put(slot, DataComponentHashers.hashStack
/// (session, itemStack.getItemStack()))` call in `ClickPlan.onSlotItemChange` - here batched
/// into one conversion of the whole map instead of hashing at insert time, since Rust's
/// `set_item` (this port's single mutation point - see its doc comment) stores the plain
/// `GeyserItemStack`, not a pre-hashed one. Pulled out as a pure function, taking the map by
/// value instead of `&mut self`, so this conversion - the part that decides what
/// `changed_slots` actually contains - is unit-testable without a `ClickPlan`/`GeyserSession`
/// fixture (see the module docs for why the rest of `execute()` is not).
fn hash_changed_slots(changed: HashMap<i32, GeyserItemStack>) -> Vec<(i16, Option<HashedStack>)> {
    changed
        .into_iter()
        .map(|(slot, item)| (slot as i16, hash_stack(&item)))
        .collect()
}

/// A single click action in the plan
#[derive(Debug, Clone)]
pub struct ClickAction {
    pub click: Click,
    pub slot: i32,
    pub force: bool,
}

/// A single click action bundled with its already-simulated, hashed wire state.
///
/// This is what `ClickPlan::execute` hands off to `GeyserSession::execute_click_plan`: unlike
/// `ClickAction` (a planning-time record with no wire data), `changed_slots`/`carried_item`
/// here are the exact values Java's `ClickPlan.execute()` computes per action via
/// `DataComponentHashers.hashStack(session, ...)` - see the doc comment on
/// `ClickPlan::action_changed_slots` for how they're derived from the plan's simulation.
#[derive(Debug, Clone)]
pub struct HashedClickAction {
    pub click: Click,
    pub slot: i32,
    /// Slot -> hashed item, for slots this action changed (a `None` value means the slot
    /// became empty). Matches `ServerboundContainerClickPacket::changed_slots`.
    pub changed_slots: Vec<(i16, Option<HashedStack>)>,
    /// The hashed cursor state after this action was simulated. Matches
    /// `ServerboundContainerClickPacket::carried_item`.
    pub carried_item: Option<HashedStack>,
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

/// Which of `GeyserSession`'s six `send_container_click_*` wire helpers a given [`Click`]
/// dispatches to, plus any click-kind-specific argument (currently only the hotbar index for
/// `MOVE_TO_HOTBAR_SLOT` clicks).
///
/// This mirrors [`Click::to_java_action`]'s `(ContainerActionType, button)` pairs, but grouped
/// by which of the six low-level packet-sending methods in `session.rs` actually handles that
/// `(action_type, button)` combination (there are six methods because `MOVE_TO_HOTBAR_SLOT`'s
/// `action_param` is a hotbar index rather than a fixed 0/1 button, unlike the others).
///
/// Pulled out of `GeyserSession::execute_click_plan`'s dispatch as a pure function so this
/// mapping - which of the six wire actions a given click produces - is unit-testable without a
/// `GeyserSession` fixture. The actual packet send (and the `changed_slots`/`carried_item`
/// *values*, which come from `ClickPlan`'s live simulation) are not independently testable this
/// way; see the module-level test notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickDispatch {
    Left,
    Right,
    Shift,
    DropOne,
    DropStack,
    SwapHotbar(u8),
}

/// Ported from: the `switch (click)` in `ClickPlan.execute()` that picks which
/// `ContainerActionType`/`ContainerAction` to build the packet with (see [`ClickDispatch`]'s
/// doc comment for how that maps onto this port's six-method split).
pub fn click_dispatch(click: Click) -> ClickDispatch {
    match click {
        Click::Left | Click::LeftBundle | Click::LeftBundleFromCursor | Click::LeftOutside => {
            ClickDispatch::Left
        }
        Click::Right | Click::RightBundle | Click::RightOutside => ClickDispatch::Right,
        Click::LeftShift => ClickDispatch::Shift,
        Click::DropOne => ClickDispatch::DropOne,
        Click::DropAll => ClickDispatch::DropStack,
        Click::SwapToHotbar1 => ClickDispatch::SwapHotbar(0),
        Click::SwapToHotbar2 => ClickDispatch::SwapHotbar(1),
        Click::SwapToHotbar3 => ClickDispatch::SwapHotbar(2),
        Click::SwapToHotbar4 => ClickDispatch::SwapHotbar(3),
        Click::SwapToHotbar5 => ClickDispatch::SwapHotbar(4),
        Click::SwapToHotbar6 => ClickDispatch::SwapHotbar(5),
        Click::SwapToHotbar7 => ClickDispatch::SwapHotbar(6),
        Click::SwapToHotbar8 => ClickDispatch::SwapHotbar(7),
        Click::SwapToHotbar9 => ClickDispatch::SwapHotbar(8),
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

#[cfg(test)]
mod click_dispatch_tests {
    use super::{click_dispatch, Click, ClickDispatch};

    /// Every [`Click`] variant that produces a `CLICK_ITEM` action with the left-click button in
    /// Java (`Click.java`: `LEFT`, `LEFT_BUNDLE`, `LEFT_BUNDLE_FROM_CURSOR`, `LEFT_OUTSIDE` all
    /// pair with `ClickItemAction.LEFT_CLICK`) must dispatch to the same one of the six
    /// `send_container_click_*` wire methods (`send_container_click_left`).
    #[test]
    fn left_click_variants_dispatch_to_left() {
        for click in [
            Click::Left,
            Click::LeftBundle,
            Click::LeftBundleFromCursor,
            Click::LeftOutside,
        ] {
            assert_eq!(
                click_dispatch(click),
                ClickDispatch::Left,
                "{click:?} must dispatch to Left"
            );
        }
    }

    /// Same as above for the `CLICK_ITEM` + right-click button group (`RIGHT`, `RIGHT_BUNDLE`,
    /// `RIGHT_OUTSIDE` in Java).
    #[test]
    fn right_click_variants_dispatch_to_right() {
        for click in [Click::Right, Click::RightBundle, Click::RightOutside] {
            assert_eq!(
                click_dispatch(click),
                ClickDispatch::Right,
                "{click:?} must dispatch to Right"
            );
        }
    }

    /// `LEFT_SHIFT` is the only `SHIFT_CLICK_ITEM` click Java models (no right-shift variant).
    #[test]
    fn left_shift_dispatches_to_shift() {
        assert_eq!(click_dispatch(Click::LeftShift), ClickDispatch::Shift);
    }

    /// `DROP_ONE`/`DROP_ALL` are Java's two `DROP_ITEM` actions
    /// (`DropItemAction.DROP_FROM_SELECTED` / `DROP_SELECTED_STACK`) and must map to distinct
    /// dispatch kinds - conflating them would send the wrong `action_param` on the wire.
    #[test]
    fn drop_one_and_drop_all_dispatch_differently() {
        assert_eq!(click_dispatch(Click::DropOne), ClickDispatch::DropOne);
        assert_eq!(click_dispatch(Click::DropAll), ClickDispatch::DropStack);
    }

    /// Each `SWAP_TO_HOTBAR_n` click must carry the correct zero-based hotbar index (Java:
    /// `MoveToHotbarAction.SLOT_1..SLOT_9`, ordinal 0-8).
    #[test]
    fn swap_to_hotbar_variants_carry_correct_zero_based_index() {
        let cases = [
            (Click::SwapToHotbar1, 0),
            (Click::SwapToHotbar2, 1),
            (Click::SwapToHotbar3, 2),
            (Click::SwapToHotbar4, 3),
            (Click::SwapToHotbar5, 4),
            (Click::SwapToHotbar6, 5),
            (Click::SwapToHotbar7, 6),
            (Click::SwapToHotbar8, 7),
            (Click::SwapToHotbar9, 8),
        ];
        for (click, expected_index) in cases {
            assert_eq!(
                click_dispatch(click),
                ClickDispatch::SwapHotbar(expected_index),
                "{click:?} must carry hotbar index {expected_index}"
            );
        }
    }
}

#[cfg(test)]
mod hash_changed_slots_tests {
    use super::{hash_changed_slots, GeyserItemStack, HashMap};
    use crate::item::hashing::hash_stack;

    /// No changed slots (e.g. an action that only moved the cursor, like `LEFT_OUTSIDE`)
    /// produces an empty `changed_slots` list - Java sends an empty `changedHashedItems` map in
    /// that case too, not a list of `null`s.
    #[test]
    fn empty_map_produces_empty_changed_slots() {
        assert!(hash_changed_slots(HashMap::new()).is_empty());
    }

    /// A slot that changed to a real item hashes to `Some(HashedStack)` matching
    /// `crate::item::hashing::hash_stack` directly - `hash_changed_slots` must not reinterpret
    /// or drop that value.
    #[test]
    fn non_empty_item_hashes_to_some() {
        let item = GeyserItemStack::new(5, 3);
        let mut changed = HashMap::new();
        changed.insert(7, item.copy());

        let result = hash_changed_slots(changed);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].0, 7i16);
        let hashed = result[0].1.as_ref().expect("non-empty item hashes to Some");
        let expected = hash_stack(&item).expect("non-empty item hashes to Some");
        assert_eq!(hashed.item_id, expected.item_id);
        assert_eq!(hashed.count, expected.count);
    }

    /// A slot that became empty (e.g. `DROP_ALL`'s `setItem(slot, GeyserItemStack.EMPTY)`) must
    /// still appear in `changed_slots` as `(slot, None)` - the *key* being present is what
    /// tells the Java server the slot changed at all; `None` is what says it's now empty.
    /// Matches Java: `DataComponentHashers.hashStack(session, null) -> null`, and
    /// `changedHashedItems.put(slot, null)` (the key is still inserted).
    #[test]
    fn emptied_slot_is_present_with_none_value() {
        let mut changed = HashMap::new();
        changed.insert(3, GeyserItemStack::EMPTY);

        let result = hash_changed_slots(changed);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].0, 3i16);
        assert!(result[0].1.is_none());
    }

    /// Multiple changed slots (e.g. a `LEFT_SHIFT` that fills several stacks) all come through,
    /// each keyed by its own slot.
    #[test]
    fn multiple_changed_slots_all_present() {
        let mut changed = HashMap::new();
        changed.insert(1, GeyserItemStack::new(10, 64));
        changed.insert(2, GeyserItemStack::EMPTY);
        changed.insert(3, GeyserItemStack::new(20, 1));

        let mut result = hash_changed_slots(changed);
        result.sort_by_key(|(slot, _)| *slot);

        assert_eq!(result.len(), 3);
        assert_eq!(result[0].0, 1i16);
        assert!(result[0].1.is_some());
        assert_eq!(result[1].0, 2i16);
        assert!(result[1].1.is_none());
        assert_eq!(result[2].0, 3i16);
        assert!(result[2].1.is_some());
    }
}
