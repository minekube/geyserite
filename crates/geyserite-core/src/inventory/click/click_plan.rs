//! Click plan for inventory operations
//!
//! Ported from: org/geysermc/geyser/inventory/click/ClickPlan.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/click/ClickPlan.java

use crate::inventory::GeyserItemStack;
use crate::inventory::SlotType;

/// Plan for executing a series of inventory click actions
pub struct ClickPlan<GetSlotType, GetHotbarOffset, GetItem>
where
    GetSlotType: Fn(i32) -> SlotType,
    GetHotbarOffset: Fn(i32) -> i32,
    GetItem: Fn(i32) -> GeyserItemStack,
{
    actions: Vec<(Click, i32)>,
    cursor: GeyserItemStack,
    grid_size: i32,
    get_slot_type: GetSlotType,
    get_hotbar_offset: GetHotbarOffset,
    get_item: GetItem,
    desired_bundle_slot: Option<usize>,
    execution_began: bool,
}

impl<GetSlotType, GetHotbarOffset, GetItem> ClickPlan<GetSlotType, GetHotbarOffset, GetItem>
where
    GetSlotType: Fn(i32) -> SlotType,
    GetHotbarOffset: Fn(i32) -> i32,
    GetItem: Fn(i32) -> GeyserItemStack,
{
    pub fn new(
        cursor: GeyserItemStack,
        grid_size: i32,
        get_slot_type: GetSlotType,
        get_hotbar_offset: GetHotbarOffset,
        get_item: GetItem,
    ) -> Self {
        Self {
            actions: Vec::new(),
            cursor,
            grid_size,
            get_slot_type,
            get_hotbar_offset,
            get_item,
            desired_bundle_slot: None,
            execution_began: false,
        }
    }

    pub fn add(&mut self, click: Click, slot: i32) {
        self.actions.push((click, slot));
    }

    pub fn begin_execution(&mut self) {
        self.execution_began = true;
    }

    pub fn planned_clicks(&self) -> &[(Click, i32)] {
        &self.actions
    }

    pub fn desired_bundle_slot(&self) -> Option<usize> {
        self.desired_bundle_slot
    }

    pub fn set_desired_bundle_slot(&mut self, slot: usize) {
        self.desired_bundle_slot = Some(slot);
    }

    pub fn is_completed(&self) -> bool {
        self.actions.is_empty()
    }

    pub fn size(&self) -> usize {
        self.actions.len()
    }

    /// Get the current cursor item
    pub fn cursor(&self) -> &GeyserItemStack {
        &self.cursor
    }

    /// Get the grid size
    pub fn grid_size(&self) -> i32 {
        self.grid_size
    }

    /// Get the slot type for a slot
    pub fn slot_type(&self, slot: i32) -> SlotType {
        (self.get_slot_type)(slot)
    }

    /// Get the hotbar offset for a slot
    pub fn hotbar_offset(&self, slot: i32) -> i32 {
        (self.get_hotbar_offset)(slot)
    }

    /// Get the item at a slot
    pub fn item(&self, slot: i32) -> GeyserItemStack {
        (self.get_item)(slot)
    }
}

/// A single click action in an inventory
#[derive(Debug, Clone)]
pub struct ClickAction {
    pub slot: i32,
    pub action_type: ClickActionType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickActionType {
    LeftClick,
    RightClick,
    ShiftLeftClick,
    ShiftRightClick,
    DropOne,
    DropAll,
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
    pub const OUTSIDE_SLOT: i32 = -999;
}

/// Container action type
/// TODO: Port from ContainerActionType.java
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
/// TODO: Port from ContainerAction.java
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

/// Calculate bundle weight
///
/// Ported from: BundleInventoryTranslator.calculateBundleWeight
pub fn calculate_bundle_weight(_contents: &[GeyserItemStack]) -> crate::util::fraction::Fraction {
    // TODO: Implement actual bundle weight calculation
    crate::util::fraction::Fraction::ZERO
}

/// Get capacity for item stack
///
/// Ported from: BundleInventoryTranslator.capacityForItemStack
pub fn capacity_for_item_stack(_bundle_weight: &crate::util::fraction::Fraction, _item_stack: &GeyserItemStack) -> i32 {
    // TODO: Implement actual capacity calculation
    64
}
