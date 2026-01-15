//! Click plan for inventory operations
//!
//! Ported from: org/geysermc/geyser/inventory/click/ClickPlan.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/click/ClickPlan.java

use std::collections::VecDeque;

/// Plan for executing a series of inventory click actions
pub struct ClickPlan {
    actions: VecDeque<ClickAction>,
}

impl ClickPlan {
    pub fn new() -> Self {
        Self {
            actions: VecDeque::new(),
        }
    }

    pub fn add(&mut self, action: ClickAction) {
        self.actions.push_back(action);
    }

    pub fn execute(&mut self) -> Option<ClickAction> {
        self.actions.pop_front()
    }

    pub fn is_completed(&self) -> bool {
        self.actions.is_empty()
    }

    pub fn size(&self) -> usize {
        self.actions.len()
    }
}

impl Default for ClickPlan {
    fn default() -> Self {
        Self::new()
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

/// Click type (stub - needs proper implementation)
/// TODO: Port from Click.java
#[derive(Debug, Clone, Copy)]
pub struct Click {
    pub action_type: ClickActionType,
}

impl Click {
    pub fn new(action_type: ClickActionType) -> Self {
        Self { action_type }
    }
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

/// Calculate bundle weight (stub)
/// TODO: Implement bundle item weight calculation
pub fn calculate_bundle_weight(_item: &str) -> i32 {
    0
}

/// Get capacity for item stack (stub)
/// TODO: Implement item stack capacity calculation
pub fn capacity_for_item_stack(_item: &str) -> i32 {
    64
}
