//! A series of clicks, simulated before they are sent to the Java server.
//!
//! Ported from: org/geysermc/geyser/inventory/click/ClickPlan.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/click/ClickPlan.java

use std::collections::{BTreeMap, BTreeSet};

use super::Click;
use crate::inventory::{GeyserItemStack, SlotType};
use crate::translator::inventory::bundle::{calculate_bundle_weight, capacity_for_item_stack};

/// What a plan has to know of the inventory it clicks in.
///
/// Slots are numbered as Java does for the open window: the container's own come first, then
/// the player's 36.
pub trait ClickInventory {
    fn item(&self, slot: i32) -> GeyserItemStack;
    fn cursor(&self) -> GeyserItemStack;
    /// All slots, including those of the player
    fn total_size(&self) -> i32;
    /// The slots the container adds to those of the player
    fn container_size(&self) -> i32;
    fn slot_type(&self, slot: i32) -> SlotType;
    /// The amount of crafting slots, or -1
    fn grid_size(&self) -> i32;
    fn offset_for_hotbar(&self, slot: i32) -> i32;
    fn max_stack_size(&self, item: &GeyserItemStack) -> i32;
    fn can_stack(&self, item1: &GeyserItemStack, item2: &GeyserItemStack) -> bool;
    /// Takes one click from what is left for this tick, `false` if nothing is
    fn take_click(&self) -> bool;
}

/// How many clicks a session may send to the Java server per tick. Far above what a player does.
pub const MAX_CLICKS_PER_TICK: i32 = 512;

/// A request needs more clicks than the session has left in this tick
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickLimitReached;

/// The state ids of the open window.
///
/// Ported from: the state id part of `Inventory.java`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateIds {
    pub current: i32,
    /// -1 as long as it wasn't needed
    pub next: i32,
}

impl StateIds {
    fn in_use(self) -> i32 {
        if self.next == -1 {
            self.current
        } else {
            self.next
        }
    }

    pub fn increment(&mut self, count: i32) {
        self.next = (self.in_use() + count) & 0x7FFF;
    }
}

/// What the Bedrock client has to hear about a bundle whose contents changed.
#[derive(Debug, Clone)]
pub enum BundleEffect {
    /// Java learns of the selected item before the click that takes it out
    Select { slot: i32, index: i32 },
    Added { bundle: GeyserItemStack },
    Removed { bundle: GeyserItemStack, index: usize },
}

/// One click with everything its packet needs.
#[derive(Debug, Clone)]
pub struct PlannedClick {
    pub click: Click,
    pub slot: i32,
    pub state_id: i32,
    pub changed_slots: BTreeMap<i32, GeyserItemStack>,
    pub carried_item: GeyserItemStack,
    pub bundle_effects: Vec<BundleEffect>,
}

#[derive(Debug, Clone, Copy)]
struct ClickAction {
    click: Click,
    slot: i32,
}

/// Allows complex operations, like moving a few items from one slot to another, to be broken
/// down into the clicks a Java client has.
pub struct ClickPlan<'a> {
    inventory: &'a dyn ClickInventory,
    plan: Vec<ClickAction>,
    simulated_items: BTreeMap<i32, GeyserItemStack>,
    /// Any slot that is changed during the execution ends up in the packet of that click
    changed_items: Option<BTreeMap<i32, GeyserItemStack>>,
    simulated_cursor: GeyserItemStack,
    desired_bundle_slot: usize,
    reported_slots: BTreeSet<i32>,
    bundle_effects: Vec<BundleEffect>,
    execution_began: bool,
}

impl<'a> ClickPlan<'a> {
    pub fn new(inventory: &'a dyn ClickInventory) -> Self {
        Self {
            inventory,
            plan: Vec::new(),
            simulated_items: BTreeMap::new(),
            changed_items: None,
            simulated_cursor: inventory.cursor(),
            desired_bundle_slot: 0,
            reported_slots: BTreeSet::new(),
            bundle_effects: Vec::new(),
            execution_began: false,
        }
    }

    fn reset_simulation(&mut self) {
        self.simulated_items.clear();
        self.simulated_cursor = self.inventory.cursor();
    }

    /// Adds a click and simulates it: the contents of the simulation are used in complex,
    /// multi-stage tasks such as autocrafting.
    ///
    /// Nothing is sent before a plan is executed, so a request can still be refused as a whole when
    /// the limit is reached.
    pub fn add(&mut self, click: Click, slot: i32) -> Result<(), ClickLimitReached> {
        if !self.inventory.take_click() {
            return Err(ClickLimitReached);
        }
        self.add_uncounted(click, slot);
        Ok(())
    }

    /// Adds a click that stands for something Java doesn't limit
    pub fn add_uncounted(&mut self, click: Click, slot: i32) {
        assert!(!self.execution_began, "ClickPlan already executed");
        let slot = if matches!(click, Click::LeftOutside | Click::RightOutside) {
            Click::OUTSIDE_SLOT
        } else {
            slot
        };
        let action = ClickAction { click, slot };
        self.plan.push(action);
        self.simulate_action(action);
    }

    /// The clicks as they have to be sent. [`Self::simulated_cursor`] and
    /// [`Self::simulated_items`] are what the inventory contains afterwards.
    pub fn execute(
        &mut self,
        state_ids: &mut StateIds,
        crafting_table: bool,
        emulate_post_1_16_logic: bool,
        mut refresh: bool,
    ) -> Vec<PlannedClick> {
        self.execution_began = true;
        // Update the inventory after the simulation to avoid a net id desync
        self.reset_simulation();

        let plan = self.plan.clone();
        let mut clicks = Vec::with_capacity(plan.len());
        for (index, action) in plan.iter().copied().enumerate() {
            if action.slot != Click::OUTSIDE_SLOT
                && self.inventory.slot_type(action.slot) != SlotType::Normal
            {
                // Needed with Paper 1.16.5
                refresh = true;
            }
            self.changed_items = Some(BTreeMap::new());

            let (state_id, carried_item) = if emulate_post_1_16_logic {
                let state_id = self.state_id_hack(state_ids, crafting_table, action);
                // The action must be simulated first as Java expects the new contents of the
                // cursor (as of 1.18.1)
                self.simulate_action(action);
                (state_id, self.simulated_cursor.copy())
            } else {
                let carried_item = if index + 1 == plan.len() && refresh {
                    // Doesn't have the intended effect with state ids since this won't cause a
                    // complete window refresh
                    GeyserItemStack::new(1, 127)
                } else if matches!(action.click, Click::DropOne | Click::DropAll)
                    || action.slot == Click::OUTSIDE_SLOT
                {
                    GeyserItemStack::EMPTY
                } else {
                    self.item(action.slot)
                };
                self.simulate_action(action);
                (state_ids.current, carried_item)
            };

            if index == 0 {
                let reported = self.reported_slots.iter().map(|slot| (*slot, self.item(*slot))).collect::<Vec<_>>();
                self.changed_items.get_or_insert_default().extend(reported);
            }

            clicks.push(PlannedClick {
                click: action.click,
                slot: action.slot,
                state_id,
                changed_slots: self.changed_items.take().unwrap_or_default(),
                carried_item,
                bundle_effects: std::mem::take(&mut self.bundle_effects),
            });
        }
        clicks
    }

    /// Creative mode has no clicks: the server is told what the changed slots contain.
    pub fn execute_for_creative_mode(
        &mut self,
    ) -> (BTreeMap<i32, GeyserItemStack>, Vec<BundleEffect>) {
        self.execution_began = true;
        self.reset_simulation();
        self.changed_items = Some(BTreeMap::new());
        for action in self.plan.clone() {
            self.simulate_action(action);
        }
        (
            self.changed_items.take().unwrap_or_default(),
            std::mem::take(&mut self.bundle_effects),
        )
    }

    pub fn inventory(&self) -> &'a dyn ClickInventory {
        self.inventory
    }

    pub fn can_stack(&self, slot: i32, item: &GeyserItemStack) -> bool {
        self.inventory.can_stack(&self.item(slot), item)
    }

    pub fn is_empty(&self, slot: i32) -> bool {
        self.item(slot).is_empty()
    }

    /// What the slot contains after the clicks planned so far
    pub fn item(&self, slot: i32) -> GeyserItemStack {
        match self.simulated_items.get(&slot) {
            Some(item) => item.clone(),
            None => self.inventory.item(slot),
        }
    }

    pub fn cursor(&self) -> &GeyserItemStack {
        &self.simulated_cursor
    }

    pub fn simulated_items(&self) -> &BTreeMap<i32, GeyserItemStack> {
        &self.simulated_items
    }

    /// Reports the contents of these slots with the first click, for slots that were changed without one. The
    /// server then corrects those that it knows differently.
    pub fn report_slots(&mut self, slots: BTreeSet<i32>) {
        self.reported_slots = slots;
    }

    pub fn set_desired_bundle_slot(&mut self, slot: usize) {
        self.desired_bundle_slot = slot;
    }

    /// The clicks planned so far
    #[cfg(test)]
    pub fn clicks(&self) -> Vec<(Click, i32)> {
        self.plan.iter().map(|action| (action.click, action.slot)).collect()
    }

    fn set_item(&mut self, slot: i32, item: GeyserItemStack) {
        if let Some(changed) = &mut self.changed_items {
            changed.insert(slot, item.clone());
        }
        self.simulated_items.insert(slot, item);
    }

    fn add_amount(&mut self, slot: i32, amount: i32) {
        let mut item = self.item(slot);
        item.add(amount);
        self.set_item(slot, item);
    }

    fn simulate_action(&mut self, action: ClickAction) {
        let slot = action.slot;
        match action.click {
            Click::LeftOutside => {
                self.simulated_cursor = GeyserItemStack::EMPTY;
                return;
            }
            Click::RightOutside => {
                if !self.simulated_cursor.is_empty() {
                    self.simulated_cursor.sub(1);
                }
                return;
            }
            _ => {}
        }

        let clicked = self.item(slot);
        if self.inventory.slot_type(slot) == SlotType::Output {
            match action.click {
                Click::Left | Click::Right => {
                    if self.simulated_cursor.is_empty() && !clicked.is_empty() {
                        self.simulated_cursor = clicked;
                    } else if self.inventory.can_stack(&self.simulated_cursor, &clicked) {
                        self.simulated_cursor.add(clicked.amount());
                    }
                    self.reduce_crafting_grid(false);
                    // Matches Java Edition 1.18.1
                    self.set_item(slot, GeyserItemStack::EMPTY);
                }
                Click::LeftShift => self.reduce_crafting_grid(true),
                _ => {}
            }
            return;
        }

        match action.click {
            Click::Left => {
                if self.inventory.can_stack(&self.simulated_cursor, &clicked) {
                    let amount = self.simulated_cursor.amount();
                    self.simulated_cursor = GeyserItemStack::EMPTY;
                    self.add_amount(slot, amount);
                } else {
                    self.swap_with_cursor(slot, clicked);
                }
            }
            Click::Right => {
                if self.simulated_cursor.is_empty() && !clicked.is_empty() {
                    // The cursor gets the larger half
                    let half = clicked.amount() / 2;
                    self.simulated_cursor = clicked.copy_with_amount(clicked.amount() - half);
                    self.set_item(slot, clicked.copy_with_amount(half));
                } else if !self.simulated_cursor.is_empty() && clicked.is_empty() {
                    let placed = self.simulated_cursor.copy_with_amount(1);
                    self.simulated_cursor.sub(1);
                    self.set_item(slot, placed);
                } else if self.inventory.can_stack(&self.simulated_cursor, &clicked) {
                    self.simulated_cursor.sub(1);
                    self.add_amount(slot, 1);
                } else {
                    // Can't stack, but both the cursor and the slot have an item
                    // (called for bundles)
                    self.swap_with_cursor(slot, clicked);
                }
            }
            Click::LeftBundle => {
                let mut bundle = clicked;
                let moved = self.add_to_bundle(&mut bundle, self.simulated_cursor.clone());
                self.set_item(slot, bundle);
                self.simulated_cursor.sub(moved);
            }
            Click::LeftBundleFromCursor => {
                let mut bundle = self.simulated_cursor.clone();
                let moved = self.add_to_bundle(&mut bundle, clicked);
                self.simulated_cursor = bundle;
                self.add_amount(slot, -moved);
            }
            Click::RightBundle => {
                if !self.simulated_cursor.is_empty() {
                    // The bundle is in the player's hand
                    let mut bundle = self.simulated_cursor.clone();
                    if let Some(item) = self.remove_from_bundle(&mut bundle, 0) {
                        self.simulated_cursor = bundle;
                        self.set_item(slot, item);
                    }
                    return;
                }

                let index = self.desired_bundle_slot;
                if self.execution_began {
                    self.bundle_effects.push(BundleEffect::Select { slot, index: index as i32 });
                }
                let mut bundle = clicked;
                if let Some(item) = self.remove_from_bundle(&mut bundle, index) {
                    self.set_item(slot, bundle);
                    self.simulated_cursor = item;
                }
            }
            Click::SwapToHotbar(hotbar_slot) => {
                let hotbar_slot = self.inventory.offset_for_hotbar(i32::from(hotbar_slot));
                let hotbar_item = self.item(hotbar_slot);
                self.set_item(slot, hotbar_item);
                self.set_item(hotbar_slot, clicked);
            }
            Click::LeftShift => self.shift_click(slot, clicked),
            Click::DropOne => {
                if !clicked.is_empty() {
                    self.add_amount(slot, -1);
                }
            }
            Click::DropAll => self.set_item(slot, GeyserItemStack::EMPTY),
            Click::LeftOutside | Click::RightOutside => {}
        }
    }

    fn swap_with_cursor(&mut self, slot: i32, clicked: GeyserItemStack) {
        let cursor = std::mem::replace(&mut self.simulated_cursor, clicked);
        self.set_item(slot, cursor);
    }

    /// Returns how much of the item fits into the bundle. Its contents only change once the
    /// plan is executed.
    fn add_to_bundle(&mut self, bundle: &mut GeyserItemStack, item: GeyserItemStack) -> i32 {
        let Some(data) = bundle.bundle_data() else {
            return 0;
        };
        let max_stack_size = |item: &GeyserItemStack| self.inventory.max_stack_size(item);
        let weight = calculate_bundle_weight(data.contents(), &max_stack_size);
        let amount =
            capacity_for_item_stack(weight, &item, &max_stack_size).min(item.amount());
        if self.execution_began {
            bundle.edit_bundle(|contents| contents.insert(0, item.copy_with_amount(amount)));
            self.bundle_effects.push(BundleEffect::Added { bundle: bundle.clone() });
        }
        amount
    }

    fn remove_from_bundle(
        &mut self,
        bundle: &mut GeyserItemStack,
        index: usize,
    ) -> Option<GeyserItemStack> {
        if index >= bundle.bundle_data()?.contents().len() {
            return None;
        }
        let item = bundle.edit_bundle(|contents| contents.remove(index));
        if self.execution_began {
            self.bundle_effects.push(BundleEffect::Removed { bundle: bundle.clone(), index });
        }
        item
    }

    /// Java fills partial stacks before it uses empty slots. Items of the container go to the
    /// main inventory before the hotbar, those of the player to the container.
    fn shift_click(&mut self, slot: i32, clicked: GeyserItemStack) {
        if clicked.is_empty() {
            return;
        }
        let ranges = if slot >= self.inventory.container_size() {
            let container = 0..self.inventory.container_size();
            vec![container]
        } else {
            let hotbar = self.inventory.offset_for_hotbar(0);
            vec![hotbar - 27..hotbar, hotbar..hotbar + 9]
        };

        let max_stack_size = self.inventory.max_stack_size(&clicked);
        let mut remaining = clicked.amount();
        for target in ranges.iter().cloned().flatten() {
            if remaining > 0 && self.can_stack(target, &clicked) {
                let moved = remaining.min(max_stack_size - self.item(target).amount());
                if moved > 0 {
                    self.add_amount(target, moved);
                    self.add_amount(slot, -moved);
                    remaining -= moved;
                }
            }
        }
        for target in ranges.into_iter().flatten() {
            if remaining > 0 && self.is_empty(target) {
                let moved = remaining.min(max_stack_size);
                self.set_item(target, clicked.copy_with_amount(moved));
                self.add_amount(slot, -moved);
                remaining -= moved;
            }
        }
    }

    /// Java will never ever send more than one container click packet per set of actions (the
    /// exception being its "quick craft" feature). Bedrock might, for one of two reasons:
    /// - It sends an item directly from one slot to another, without picking it up, that cannot
    ///   be expressed with a shift click
    /// - It wants to pick up or place an amount of items that one click cannot express
    ///
    /// Java typically doesn't increment the state id after a vanilla-accurate click packet, but
    /// it does in at least the crafting table.
    fn state_id_hack(
        &self,
        state_ids: &mut StateIds,
        crafting_table: bool,
        action: ClickAction,
    ) -> i32 {
        let state_id = state_ids.in_use();
        if crafting_table && (1..=self.inventory.grid_size()).contains(&action.slot) {
            // 1.18.1 sends a second set slot update for any action in the crafting grid, and an
            // additional packet if something is removed (Mojmap: CraftingContainer#removeItem)
            let clicked = self.item(action.slot);
            let removes_item = action.click == Click::Left
                && !clicked.is_empty()
                && !self.inventory.can_stack(&self.simulated_cursor, &clicked);
            state_ids.increment(if removes_item { 2 } else { 1 });
        }
        state_id
    }

    fn reduce_crafting_grid(&mut self, make_all: bool) {
        let grid = 1..=self.inventory.grid_size();
        let crafted = if make_all {
            grid.clone()
                .map(|slot| self.item(slot).amount())
                .filter(|amount| *amount > 0)
                .min()
                .unwrap_or(0)
        } else {
            1
        };
        for slot in grid {
            if !self.is_empty(slot) {
                // These changes should be broadcast to the server
                self.add_amount(slot, -crafted);
            }
        }
    }

    /// All slots the clicks touch, apart from outputs
    pub fn affected_slots(&self) -> BTreeSet<i32> {
        let mut affected = BTreeSet::new();
        for action in &self.plan {
            if action.slot == Click::OUTSIDE_SLOT
                || self.inventory.slot_type(action.slot) == SlotType::Output
            {
                continue;
            }
            affected.insert(action.slot);
            if let Click::SwapToHotbar(slot) = action.click {
                affected.insert(self.inventory.offset_for_hotbar(i32::from(slot)));
            }
        }
        affected
    }
}

/// An inventory made of plain items, for tests of whatever plans clicks.
#[cfg(test)]
pub(crate) mod test_inventory {
    use std::cell::Cell;

    use super::*;
    use crate::session::cache::ComponentCache;

    pub struct TestInventory {
        pub items: Vec<GeyserItemStack>,
        pub cursor: GeyserItemStack,
        pub container_size: i32,
        pub grid_size: i32,
        pub output_slot: Option<i32>,
        pub clicks_left: Cell<i32>,
    }

    impl TestInventory {
        /// A chest with the 36 slots of the player
        pub fn container(container_size: i32) -> Self {
            Self {
                items: vec![GeyserItemStack::EMPTY; container_size as usize + 36],
                cursor: GeyserItemStack::EMPTY,
                container_size,
                grid_size: -1,
                output_slot: None,
                clicks_left: Cell::new(MAX_CLICKS_PER_TICK),
            }
        }

        pub fn crafting_table() -> Self {
            Self {
                grid_size: 9,
                output_slot: Some(0),
                ..Self::container(10)
            }
        }

        pub fn with(mut self, slot: i32, item: i32, amount: i32) -> Self {
            self.items[slot as usize] = GeyserItemStack::new(item, amount);
            self
        }

        pub fn with_cursor(mut self, item: i32, amount: i32) -> Self {
            self.cursor = GeyserItemStack::new(item, amount);
            self
        }
    }

    impl ClickInventory for TestInventory {
        fn item(&self, slot: i32) -> GeyserItemStack {
            self.items[slot as usize].clone()
        }
        fn cursor(&self) -> GeyserItemStack {
            self.cursor.clone()
        }
        fn total_size(&self) -> i32 {
            self.items.len() as i32
        }
        fn container_size(&self) -> i32 {
            self.container_size
        }
        fn slot_type(&self, slot: i32) -> SlotType {
            if self.output_slot == Some(slot) {
                SlotType::Output
            } else {
                SlotType::Normal
            }
        }
        fn grid_size(&self) -> i32 {
            self.grid_size
        }
        fn offset_for_hotbar(&self, slot: i32) -> i32 {
            self.container_size + 27 + slot
        }
        fn max_stack_size(&self, _item: &GeyserItemStack) -> i32 {
            64
        }
        fn can_stack(&self, item1: &GeyserItemStack, item2: &GeyserItemStack) -> bool {
            crate::inventory::can_stack(item1, item2, &ComponentCache::new())
        }
        fn take_click(&self) -> bool {
            self.clicks_left.set(self.clicks_left.get() - 1);
            self.clicks_left.get() >= 0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_inventory::TestInventory;
    use super::*;

    const STONE: i32 = 1;
    const DIRT: i32 = 2;

    fn content(item: &GeyserItemStack) -> (i32, i32) {
        (item.java_id(), item.amount())
    }

    fn changes(click: &PlannedClick) -> Vec<(i32, (i32, i32))> {
        click.changed_slots.iter().map(|(slot, item)| (*slot, content(item))).collect()
    }

    fn execute(plan: &mut ClickPlan<'_>) -> Vec<PlannedClick> {
        let mut state_ids = StateIds { current: 5, next: -1 };
        plan.execute(&mut state_ids, false, true, false)
    }

    #[test]
    fn a_left_click_picks_up_and_places_a_stack() {
        let inventory = TestInventory::container(27).with(0, STONE, 10);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::Left, 0).unwrap();
        plan.add(Click::Left, 30).unwrap();

        let clicks = execute(&mut plan);
        // Every packet has the state after its own click
        assert_eq!(content(&clicks[0].carried_item), (STONE, 10));
        assert_eq!(changes(&clicks[0]), [(0, (0, 0))]);
        assert_eq!(content(&clicks[1].carried_item), (0, 0));
        assert_eq!(changes(&clicks[1]), [(30, (STONE, 10))]);
        assert_eq!(plan.affected_slots().into_iter().collect::<Vec<_>>(), [0, 30]);
    }

    #[test]
    fn a_plan_ends_when_the_clicks_of_the_tick_are_used_up() {
        let inventory = TestInventory::container(27).with(0, STONE, 10);
        inventory.clicks_left.set(1);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::Left, 0).unwrap();
        assert!(plan.add(Click::Left, 1).is_err());
        assert_eq!(content(plan.cursor()), (STONE, 10), "the refused click changed nothing");
        // Java drops items of the hotbar without a plan
        plan.add_uncounted(Click::Left, 1);
        assert_eq!(content(&plan.item(1)), (STONE, 10));
    }

    #[test]
    fn a_left_click_merges_equal_items_and_swaps_others() {
        let inventory = TestInventory::container(27)
            .with(0, STONE, 10)
            .with(1, DIRT, 3)
            .with_cursor(STONE, 5);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::Left, 0).unwrap();
        assert_eq!(content(&plan.item(0)), (STONE, 15));
        assert!(plan.cursor().is_empty());

        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::Left, 1).unwrap();
        assert_eq!(content(&plan.item(1)), (STONE, 5));
        assert_eq!(content(plan.cursor()), (DIRT, 3));
    }

    #[test]
    fn a_right_click_halves_and_places_single_items() {
        let inventory = TestInventory::container(27).with(0, STONE, 5);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::Right, 0).unwrap();
        assert_eq!(content(&plan.item(0)), (STONE, 2));
        assert_eq!(content(plan.cursor()), (STONE, 3));
        plan.add(Click::Right, 1).unwrap();
        plan.add(Click::Right, 1).unwrap();
        assert_eq!(content(&plan.item(1)), (STONE, 2));
        assert_eq!(content(plan.cursor()), (STONE, 1));
        plan.add(Click::Right, 1).unwrap();
        assert!(plan.cursor().is_empty());
    }

    #[test]
    fn a_shift_click_fills_stacks_before_empty_slots() {
        let inventory = TestInventory::container(27)
            .with(0, STONE, 64)
            .with(28, STONE, 60)
            .with(54, STONE, 63);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::LeftShift, 0).unwrap();
        assert_eq!(content(&plan.item(28)), (STONE, 64));
        assert_eq!(content(&plan.item(54)), (STONE, 64));
        assert_eq!(content(&plan.item(27)), (STONE, 59));
        assert!(plan.is_empty(0));

        // From the player to the chest
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::LeftShift, 28).unwrap();
        assert_eq!(content(&plan.item(1)), (STONE, 60));
        assert!(plan.is_empty(28));
    }

    #[test]
    fn a_hotbar_key_swaps_with_the_player_slots_of_the_window() {
        let inventory = TestInventory::container(27).with(3, STONE, 1).with(56, DIRT, 2);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::SwapToHotbar(2), 3).unwrap();
        let clicks = execute(&mut plan);
        assert_eq!(changes(&clicks[0]), [(3, (DIRT, 2)), (56, (STONE, 1))]);
        assert_eq!(plan.affected_slots().into_iter().collect::<Vec<_>>(), [3, 56]);
    }

    #[test]
    fn drops_leave_the_cursor_alone_unless_it_is_dropped() {
        let inventory = TestInventory::container(27).with(0, STONE, 2).with_cursor(DIRT, 2);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::DropOne, 0).unwrap();
        assert_eq!(content(&plan.item(0)), (STONE, 1));
        plan.add(Click::DropAll, 0).unwrap();
        assert!(plan.is_empty(0));
        assert_eq!(content(plan.cursor()), (DIRT, 2));
        plan.add(Click::RightOutside, 7).unwrap();
        assert_eq!(content(plan.cursor()), (DIRT, 1));
        plan.add(Click::LeftOutside, 7).unwrap();
        assert!(plan.cursor().is_empty());
        assert_eq!(execute(&mut plan)[3].slot, Click::OUTSIDE_SLOT);
        // Outside is no slot whose contents could be reported
        assert_eq!(plan.affected_slots().into_iter().collect::<Vec<_>>(), [0]);
    }

    #[test]
    fn taking_the_output_uses_up_the_grid() {
        let inventory =
            TestInventory::crafting_table().with(0, DIRT, 4).with(1, STONE, 3).with(5, STONE, 2);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::Left, 0).unwrap();
        assert_eq!(content(plan.cursor()), (DIRT, 4));
        assert_eq!(content(&plan.item(1)), (STONE, 2));
        assert_eq!(content(&plan.item(5)), (STONE, 1));
        assert!(plan.is_empty(0));
        assert!(plan.affected_slots().is_empty());

        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::LeftShift, 0).unwrap();
        assert_eq!(content(&plan.item(1)), (STONE, 1));
        assert!(plan.is_empty(5));
    }

    #[test]
    fn slots_that_changed_without_a_click_are_reported_with_the_first() {
        let inventory = TestInventory::crafting_table().with(0, STONE, 1).with(1, DIRT, 2).with(2, DIRT, 1).with(20, DIRT, 5);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::LeftShift, 0).unwrap();
        plan.add(Click::Left, 20).unwrap();
        plan.report_slots([1, 2, 20, 21].into());
        let clicks = execute(&mut plan);
        // As they are after the click, which used up a part of the grid
        assert_eq!(changes(&clicks[0]), [(1, (DIRT, 1)), (2, (0, 0)), (20, (DIRT, 5)), (21, (0, 0))]);
        assert_eq!(changes(&clicks[1]), [(20, (0, 0))]);
    }

    #[test]
    fn clicks_in_the_crafting_grid_advance_the_state_id() {
        let inventory = TestInventory::crafting_table().with(1, STONE, 3).with(10, STONE, 5);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::Left, 1).unwrap();
        plan.add(Click::Right, 2).unwrap();
        plan.add(Click::Left, 10).unwrap();
        let mut state_ids = StateIds { current: 5, next: -1 };
        let clicks = plan.execute(&mut state_ids, true, true, false);
        // Removing an item counts twice, placing one once, the player's slots not at all
        assert_eq!(clicks.iter().map(|c| c.state_id).collect::<Vec<_>>(), [5, 7, 8]);
        assert_eq!(state_ids, StateIds { current: 5, next: 8 });

        let mut state_ids = StateIds { current: 0x7FFF, next: -1 };
        state_ids.increment(1);
        assert_eq!(state_ids.next, 0);
    }

    #[test]
    fn servers_before_1_17_get_the_clicked_item() {
        let inventory = TestInventory::container(27).with(0, STONE, 10);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::Left, 0).unwrap();
        plan.add(Click::Left, 1).unwrap();
        let mut state_ids = StateIds { current: 0, next: -1 };
        let clicks = plan.execute(&mut state_ids, false, false, true);
        assert_eq!(content(&clicks[0].carried_item), (STONE, 10));
        // An impossible item makes the server send the window again
        assert_eq!(content(&clicks[1].carried_item), (1, 127));
    }

    #[test]
    fn creative_mode_reports_the_slots_that_changed() {
        let inventory = TestInventory::container(27).with(0, STONE, 10);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::Left, 0).unwrap();
        plan.add(Click::Left, 1).unwrap();
        let (changed, _) = plan.execute_for_creative_mode();
        let changed: Vec<_> = changed.iter().map(|(slot, item)| (*slot, content(item))).collect();
        assert_eq!(changed, [(0, (0, 0)), (1, (STONE, 10))]);
    }

    fn bundle(contents: Vec<GeyserItemStack>) -> GeyserItemStack {
        let mut item = GeyserItemStack::new(500, 1);
        item.set_bundle_data(Some(crate::session::cache::BundleData::with_contents(contents)));
        item
    }

    fn bundled(item: &GeyserItemStack) -> Vec<(i32, i32)> {
        item.bundle_data().unwrap().contents().iter().map(content).collect()
    }

    #[test]
    fn a_bundle_takes_what_fits() {
        let mut inventory = TestInventory::container(27).with_cursor(STONE, 40);
        inventory.items[0] = bundle(vec![GeyserItemStack::new(DIRT, 32)]);
        let mut plan = ClickPlan::new(&inventory);
        plan.add(Click::LeftBundle, 0).unwrap();
        let clicks = execute(&mut plan);
        assert_eq!(bundled(&clicks[0].changed_slots[&0]), [(STONE, 32), (DIRT, 32)]);
        assert_eq!(content(&clicks[0].carried_item), (STONE, 8));
        assert!(matches!(clicks[0].bundle_effects[..], [BundleEffect::Added { .. }]));
    }

    #[test]
    fn the_selected_item_leaves_the_bundle() {
        let mut inventory = TestInventory::container(27);
        inventory.items[0] =
            bundle(vec![GeyserItemStack::new(STONE, 1), GeyserItemStack::new(DIRT, 7)]);
        let mut plan = ClickPlan::new(&inventory);
        plan.set_desired_bundle_slot(1);
        plan.add(Click::RightBundle, 0).unwrap();
        plan.add(Click::Left, 3).unwrap();
        let clicks = execute(&mut plan);
        assert_eq!(content(&clicks[0].carried_item), (DIRT, 7));
        assert_eq!(bundled(&clicks[0].changed_slots[&0]), [(STONE, 1)]);
        assert!(matches!(
            clicks[0].bundle_effects[..],
            [BundleEffect::Select { slot: 0, index: 1 }, BundleEffect::Removed { index: 1, .. }]
        ));
        assert_eq!(changes(&clicks[1]), [(3, (DIRT, 7))]);
    }
}
