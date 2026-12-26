//! Inventory click handling
//!
//! Ported from: org/geysermc/geyser/inventory/click/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/click

#[expect(clippy::module_inception, reason = "the class of Java has the same name as its package")]
mod click;
mod click_plan;

pub use click::Click;
pub use click_plan::{
    BundleEffect, ClickInventory, ClickLimitReached, ClickPlan, PlannedClick, StateIds,
    MAX_CLICKS_PER_TICK,
};
