//! Inventory click handling
//!
//! Ported from: org/geysermc/geyser/inventory/click/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/click

mod click;
mod click_plan;

pub use click::Click;
pub use click_plan::{BundleEffect, ClickInventory, ClickPlan, PlannedClick, StateIds};
