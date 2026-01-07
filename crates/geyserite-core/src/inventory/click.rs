//! Click types and click plan for inventory operations
//!
//! Ported from: org/geysermc/geyser/inventory/click/Click.java
//!              org/geysermc/geyser/inventory/click/ClickPlan.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/click

use std::collections::{HashMap, HashSet};
use super::item_stack::{can_stack, GeyserItemStack};
use super::slot::SlotType;

/// Slot index for clicking outside the inventory window
pub const OUTSIDE_SLOT: i32 = -999;

/// Container action types for Java protocol
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerActionType {
    ClickItem,
    ShiftClickItem,
    MoveToHotbarSlot,
    DropItem,
}

/// Click item actions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickItemAction {
    LeftClick,
    RightClick,
}

/// Drop item actions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropItemAction {
    DropFromSelected,
    DropSelectedStack,
}

/// Move to hotbar actions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveToHotbarAction {
    Slot1,
    Slot2,
    Slot3,
    Slot4,
    Slot5,
    Slot6,
    Slot7,
    Slot8,
    Slot9,
}

impl MoveToHotbarAction {
    /// Get the slot index (0-8)
    pub fn slot_index(&self) -> usize {
        match self {
            Self::Slot1 => 0,
            Self::Slot2 => 1,
            Self::Slot3 => 2,
            Self::Slot4 => 3,
            Self::Slot5 => 4,
            Self::Slot6 => 5,
            Self::Slot7 => 6,
            Self::Slot8 => 7,
            Self::Slot9 => 8,
        }
    }
}

/// Container action wrapper
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerAction {
    Click(ClickItemAction),
    Drop(DropItemAction),
    MoveToHotbar(MoveToHotbarAction),
    ShiftClick,
}

/// Click types that can be simulated
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// Left click on a slot
    Left,
    /// Left click on a bundle to insert cursor contents
    LeftBundle,
    /// Left click with bundle in cursor to insert slot contents
    LeftBundleFromCursor,
    /// Right click on a slot
    Right,
    /// Right click on a bundle to extract item
    RightBundle,
    /// Shift + left click (quick move)
    LeftShift,
    /// Drop one item (Q key)
    DropOne,
    /// Drop all items (Ctrl+Q)
    DropAll,
    /// Left click outside inventory (drop all from cursor)
    LeftOutside,
    /// Right click outside inventory (drop one from cursor)
    RightOutside,
    /// Swap with hotbar slot 1
    SwapToHotbar1,
    /// Swap with hotbar slot 2
    SwapToHotbar2,
    /// Swap with hotbar slot 3
    SwapToHotbar3,
    /// Swap with hotbar slot 4
    SwapToHotbar4,
    /// Swap with hotbar slot 5
    SwapToHotbar5,
    /// Swap with hotbar slot 6
    SwapToHotbar6,
    /// Swap with hotbar slot 7
    SwapToHotbar7,
    /// Swap with hotbar slot 8
    SwapToHotbar8,
    /// Swap with hotbar slot 9
    SwapToHotbar9,
}

impl Click {
    /// Get the container action type for this click
    pub fn action_type(&self) -> ContainerActionType {
        match self {
            Self::Left | Self::LeftBundle | Self::LeftBundleFromCursor |
            Self::Right | Self::RightBundle |
            Self::LeftOutside | Self::RightOutside => ContainerActionType::ClickItem,
            Self::LeftShift => ContainerActionType::ShiftClickItem,
            Self::DropOne | Self::DropAll => ContainerActionType::DropItem,
            Self::SwapToHotbar1 | Self::SwapToHotbar2 | Self::SwapToHotbar3 |
            Self::SwapToHotbar4 | Self::SwapToHotbar5 | Self::SwapToHotbar6 |
            Self::SwapToHotbar7 | Self::SwapToHotbar8 | Self::SwapToHotbar9 => {
                ContainerActionType::MoveToHotbarSlot
            }
        }
    }

    /// Get the container action for this click
    pub fn action(&self) -> ContainerAction {
        match self {
            Self::Left | Self::LeftBundle | Self::LeftBundleFromCursor |
            Self::LeftOutside => ContainerAction::Click(ClickItemAction::LeftClick),
            Self::Right | Self::RightBundle | Self::RightOutside => {
                ContainerAction::Click(ClickItemAction::RightClick)
            }
            Self::LeftShift => ContainerAction::ShiftClick,
            Self::DropOne => ContainerAction::Drop(DropItemAction::DropFromSelected),
            Self::DropAll => ContainerAction::Drop(DropItemAction::DropSelectedStack),
            Self::SwapToHotbar1 => ContainerAction::MoveToHotbar(MoveToHotbarAction::Slot1),
            Self::SwapToHotbar2 => ContainerAction::MoveToHotbar(MoveToHotbarAction::Slot2),
            Self::SwapToHotbar3 => ContainerAction::MoveToHotbar(MoveToHotbarAction::Slot3),
            Self::SwapToHotbar4 => ContainerAction::MoveToHotbar(MoveToHotbarAction::Slot4),
            Self::SwapToHotbar5 => ContainerAction::MoveToHotbar(MoveToHotbarAction::Slot5),
            Self::SwapToHotbar6 => ContainerAction::MoveToHotbar(MoveToHotbarAction::Slot6),
            Self::SwapToHotbar7 => ContainerAction::MoveToHotbar(MoveToHotbarAction::Slot7),
            Self::SwapToHotbar8 => ContainerAction::MoveToHotbar(MoveToHotbarAction::Slot8),
            Self::SwapToHotbar9 => ContainerAction::MoveToHotbar(MoveToHotbarAction::Slot9),
        }
    }

    /// Get the hotbar slot for swap clicks, if applicable
    pub fn hotbar_slot(&self) -> Option<usize> {
        match self {
            Self::SwapToHotbar1 => Some(0),
            Self::SwapToHotbar2 => Some(1),
            Self::SwapToHotbar3 => Some(2),
            Self::SwapToHotbar4 => Some(3),
            Self::SwapToHotbar5 => Some(4),
            Self::SwapToHotbar6 => Some(5),
            Self::SwapToHotbar7 => Some(6),
            Self::SwapToHotbar8 => Some(7),
            Self::SwapToHotbar9 => Some(8),
            _ => None,
        }
    }

    /// Get the click for a hotbar slot swap
    pub fn for_hotbar_swap(slot: usize) -> Option<Self> {
        match slot {
            0 => Some(Self::SwapToHotbar1),
            1 => Some(Self::SwapToHotbar2),
            2 => Some(Self::SwapToHotbar3),
            3 => Some(Self::SwapToHotbar4),
            4 => Some(Self::SwapToHotbar5),
            5 => Some(Self::SwapToHotbar6),
            6 => Some(Self::SwapToHotbar7),
            7 => Some(Self::SwapToHotbar8),
            8 => Some(Self::SwapToHotbar9),
            _ => None,
        }
    }
}

/// A single click action in a plan
#[derive(Debug, Clone)]
struct ClickAction {
    click: Click,
    slot: i32,
    force: bool,
}

/// Plans and simulates inventory click operations
///
/// The ClickPlan is used to translate Bedrock inventory actions into
/// Java container click packets. It maintains a simulated state of
/// the inventory to ensure accurate translation.
pub struct ClickPlan {
    /// Planned actions
    plan: Vec<ClickAction>,
    /// Simulated item states (slot -> item)
    simulated_items: HashMap<i32, GeyserItemStack>,
    /// Simulated cursor item
    simulated_cursor: GeyserItemStack,
    /// Grid size for crafting (if applicable)
    grid_size: i32,
    /// Function to get slot type
    slot_type_fn: Box<dyn Fn(i32) -> SlotType>,
    /// Function to get hotbar offset
    hotbar_offset_fn: Box<dyn Fn(usize) -> usize>,
    /// Original inventory items accessor
    get_item_fn: Box<dyn Fn(i32) -> GeyserItemStack>,
    /// Whether execution has begun
    execution_began: bool,
}

impl ClickPlan {
    /// Create a new click plan
    pub fn new<F, G, H>(
        cursor: GeyserItemStack,
        grid_size: i32,
        slot_type_fn: F,
        hotbar_offset_fn: G,
        get_item_fn: H,
    ) -> Self
    where
        F: Fn(i32) -> SlotType + 'static,
        G: Fn(usize) -> usize + 'static,
        H: Fn(i32) -> GeyserItemStack + 'static,
    {
        Self {
            plan: Vec::new(),
            simulated_items: HashMap::new(),
            simulated_cursor: cursor,
            grid_size,
            slot_type_fn: Box::new(slot_type_fn),
            hotbar_offset_fn: Box::new(hotbar_offset_fn),
            get_item_fn: Box::new(get_item_fn),
            execution_began: false,
        }
    }

    /// Add a click action to the plan
    pub fn add(&mut self, click: Click, slot: i32) {
        self.add_with_force(click, slot, false);
    }

    /// Add a click action with force flag
    pub fn add_with_force(&mut self, click: Click, slot: i32, force: bool) {
        if self.execution_began {
            panic!("ClickPlan already executed");
        }

        let slot = match click {
            Click::LeftOutside | Click::RightOutside => OUTSIDE_SLOT,
            _ => slot,
        };

        let action = ClickAction { click, slot, force };
        self.simulate_action(&action);
        self.plan.push(action);
    }

    /// Get the simulated cursor item
    pub fn cursor(&self) -> &GeyserItemStack {
        &self.simulated_cursor
    }

    /// Get a simulated item at a slot
    pub fn get_item(&mut self, slot: i32) -> &GeyserItemStack {
        if !self.simulated_items.contains_key(&slot) {
            let item = (self.get_item_fn)(slot).copy();
            self.simulated_items.insert(slot, item);
        }
        self.simulated_items.get(&slot).unwrap()
    }

    /// Check if a slot is empty in the simulation
    pub fn is_empty(&self, slot: i32) -> bool {
        self.simulated_items
            .get(&slot)
            .map(|i| i.is_empty())
            .unwrap_or_else(|| (self.get_item_fn)(slot).is_empty())
    }

    /// Check if an item can stack with the item at a slot
    pub fn can_stack_with(&self, slot: i32, item: &GeyserItemStack) -> bool {
        let slot_item = self.simulated_items
            .get(&slot)
            .cloned()
            .unwrap_or_else(|| (self.get_item_fn)(slot));
        can_stack(&slot_item, item)
    }

    /// Get the set of affected slots
    pub fn affected_slots(&self) -> HashSet<i32> {
        let mut slots = HashSet::new();
        for action in &self.plan {
            if (self.slot_type_fn)(action.slot) != SlotType::Output && action.slot != OUTSIDE_SLOT {
                slots.insert(action.slot);
                if let Some(hotbar_slot) = action.click.hotbar_slot() {
                    slots.insert((self.hotbar_offset_fn)(hotbar_slot) as i32);
                }
            }
        }
        slots
    }

    /// Get the planned actions
    pub fn actions(&self) -> &[ClickAction] {
        &self.plan
    }

    /// Get planned actions as (Click, slot) tuples
    pub fn planned_clicks(&self) -> Vec<(Click, i32)> {
        self.plan.iter().map(|a| (a.click, a.slot)).collect()
    }

    /// Mark execution as started
    pub fn begin_execution(&mut self) {
        self.execution_began = true;
    }

    /// Simulate a click action
    fn simulate_action(&mut self, action: &ClickAction) {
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

        // Get the clicked item
        if !self.simulated_items.contains_key(&action.slot) {
            let item = (self.get_item_fn)(action.slot).copy();
            self.simulated_items.insert(action.slot, item);
        }

        let slot_type = (self.slot_type_fn)(action.slot);

        if slot_type == SlotType::Output {
            self.simulate_output_click(action);
        } else {
            self.simulate_normal_click(action);
        }
    }

    /// Simulate clicking on an output slot (crafting result)
    fn simulate_output_click(&mut self, action: &ClickAction) {
        let clicked = self.simulated_items.get(&action.slot).cloned().unwrap_or_default();

        match action.click {
            Click::Left | Click::Right => {
                if self.simulated_cursor.is_empty() && !clicked.is_empty() {
                    self.simulated_cursor = clicked.copy();
                } else if can_stack(&self.simulated_cursor, &clicked) {
                    self.simulated_cursor.add(clicked.amount());
                }
                self.reduce_crafting_grid(false);
                self.simulated_items.insert(action.slot, GeyserItemStack::EMPTY);
            }
            Click::LeftShift => {
                self.reduce_crafting_grid(true);
            }
            _ => {}
        }
    }

    /// Simulate clicking on a normal slot
    fn simulate_normal_click(&mut self, action: &ClickAction) {
        let clicked = self.simulated_items.get(&action.slot).cloned().unwrap_or_default();
        let cursor = self.simulated_cursor.clone();

        match action.click {
            Click::Left => {
                if !can_stack(&cursor, &clicked) {
                    // Swap cursor and slot
                    self.simulated_cursor = clicked;
                    self.simulated_items.insert(action.slot, cursor);
                } else {
                    // Add cursor to slot
                    self.simulated_cursor = GeyserItemStack::EMPTY;
                    let mut new_clicked = clicked.clone();
                    new_clicked.add(cursor.amount());
                    self.simulated_items.insert(action.slot, new_clicked);
                }
            }
            Click::Right => {
                if cursor.is_empty() && !clicked.is_empty() {
                    // Pick up half
                    let half = clicked.amount() / 2;
                    self.simulated_cursor = clicked.copy_with_amount(clicked.amount() - half);
                    let mut new_clicked = clicked.clone();
                    new_clicked.set_amount(half);
                    self.simulated_items.insert(action.slot, new_clicked);
                } else if !cursor.is_empty() && clicked.is_empty() {
                    // Place one from cursor
                    self.simulated_cursor.sub(1);
                    self.simulated_items.insert(action.slot, cursor.copy_with_amount(1));
                } else if can_stack(&cursor, &clicked) {
                    // Add one to slot
                    self.simulated_cursor.sub(1);
                    let mut new_clicked = clicked.clone();
                    new_clicked.add(1);
                    self.simulated_items.insert(action.slot, new_clicked);
                } else {
                    // Swap (for bundles)
                    self.simulated_cursor = clicked;
                    self.simulated_items.insert(action.slot, cursor);
                }
            }
            Click::SwapToHotbar1 | Click::SwapToHotbar2 | Click::SwapToHotbar3 |
            Click::SwapToHotbar4 | Click::SwapToHotbar5 | Click::SwapToHotbar6 |
            Click::SwapToHotbar7 | Click::SwapToHotbar8 | Click::SwapToHotbar9 => {
                if let Some(hotbar_idx) = action.click.hotbar_slot() {
                    let hotbar_slot = (self.hotbar_offset_fn)(hotbar_idx) as i32;
                    let dest_item = if self.simulated_items.contains_key(&hotbar_slot) {
                        self.simulated_items.get(&hotbar_slot).cloned().unwrap_or_default()
                    } else {
                        (self.get_item_fn)(hotbar_slot)
                    };
                    self.simulated_items.insert(action.slot, dest_item);
                    self.simulated_items.insert(hotbar_slot, clicked);
                }
            }
            Click::DropOne => {
                if !clicked.is_empty() {
                    let mut new_clicked = clicked.clone();
                    new_clicked.sub(1);
                    self.simulated_items.insert(action.slot, new_clicked);
                }
            }
            Click::DropAll => {
                self.simulated_items.insert(action.slot, GeyserItemStack::EMPTY);
            }
            Click::LeftShift => {
                // Shift-click moves the entire stack to appropriate destination
                // In player inventory: hotbar <-> main inventory
                // In container: container <-> player inventory
                if !clicked.is_empty() {
                    // For simulation purposes, we clear the source slot
                    // The actual destination is determined by the container translator
                    // and will be handled by finding appropriate destination slots
                    self.simulated_items.insert(action.slot, GeyserItemStack::EMPTY);

                    // Try to find destination slots based on slot type
                    // This is a simplified simulation - the real item movement
                    // is handled by the Java server after we send the click packet
                }
            }
            _ => {
                // Bundle clicks not implemented yet
            }
        }
    }

    /// Reduce the crafting grid after taking output
    fn reduce_crafting_grid(&mut self, make_all: bool) {
        if self.grid_size <= 0 {
            return;
        }

        let crafted = if make_all {
            let mut min_count = 0;
            for i in 0..self.grid_size {
                let slot = i + 1;
                let item = self.simulated_items
                    .get(&slot)
                    .cloned()
                    .unwrap_or_else(|| (self.get_item_fn)(slot));
                if !item.is_empty() {
                    if min_count == 0 {
                        min_count = item.amount();
                    } else {
                        min_count = min_count.min(item.amount());
                    }
                }
            }
            min_count
        } else {
            1
        };

        for i in 0..self.grid_size {
            let slot = i + 1;
            if !self.simulated_items.contains_key(&slot) {
                let item = (self.get_item_fn)(slot).copy();
                self.simulated_items.insert(slot, item);
            }
            if let Some(item) = self.simulated_items.get_mut(&slot) {
                if !item.is_empty() {
                    item.sub(crafted);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_plan() -> ClickPlan {
        ClickPlan::new(
            GeyserItemStack::EMPTY,
            -1,
            |_| SlotType::Normal,
            |slot| slot + 36,
            |_| GeyserItemStack::EMPTY,
        )
    }

    #[test]
    fn test_click_action_type() {
        assert_eq!(Click::Left.action_type(), ContainerActionType::ClickItem);
        assert_eq!(Click::LeftShift.action_type(), ContainerActionType::ShiftClickItem);
        assert_eq!(Click::DropOne.action_type(), ContainerActionType::DropItem);
        assert_eq!(Click::SwapToHotbar1.action_type(), ContainerActionType::MoveToHotbarSlot);
    }

    #[test]
    fn test_hotbar_swap_click() {
        assert_eq!(Click::for_hotbar_swap(0), Some(Click::SwapToHotbar1));
        assert_eq!(Click::for_hotbar_swap(8), Some(Click::SwapToHotbar9));
        assert_eq!(Click::for_hotbar_swap(9), None);
    }

    #[test]
    fn test_click_plan_left_outside() {
        let cursor = GeyserItemStack::new(1, 32);
        let mut plan = ClickPlan::new(
            cursor,
            -1,
            |_| SlotType::Normal,
            |slot| slot + 36,
            |_| GeyserItemStack::EMPTY,
        );

        plan.add(Click::LeftOutside, OUTSIDE_SLOT);

        assert!(plan.cursor().is_empty());
    }

    #[test]
    fn test_click_plan_right_outside() {
        let cursor = GeyserItemStack::new(1, 32);
        let mut plan = ClickPlan::new(
            cursor,
            -1,
            |_| SlotType::Normal,
            |slot| slot + 36,
            |_| GeyserItemStack::EMPTY,
        );

        plan.add(Click::RightOutside, OUTSIDE_SLOT);

        assert_eq!(plan.cursor().amount(), 31);
    }

    #[test]
    fn test_affected_slots() {
        let mut plan = create_test_plan();
        plan.add(Click::Left, 0);
        plan.add(Click::Left, 5);
        plan.add(Click::SwapToHotbar1, 10);

        let affected = plan.affected_slots();
        assert!(affected.contains(&0));
        assert!(affected.contains(&5));
        assert!(affected.contains(&10));
        assert!(affected.contains(&36)); // Hotbar slot 0
    }
}
