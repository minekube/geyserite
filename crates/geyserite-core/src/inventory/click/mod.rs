//! Inventory click handling
//!
//! Ported from: org/geysermc/geyser/inventory/click/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/click

pub mod click_plan;

pub use click_plan::{
    calculate_bundle_weight, capacity_for_item_stack, click_dispatch, get_click_for_hotbar_swap,
    Click, ClickAction, ClickDispatch, ClickPlan, ContainerAction, ContainerActionType,
    HashedClickAction, JavaContainerActionType,
};
