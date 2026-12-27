//! Geyser-only custom-item v2 components.
//!
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/geyser/GeyserBlockPlacer.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/geyser/GeyserChargeable.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/geyser/GeyserItemDataComponents.java
//! Ported from: org/geysermc/geyser/api/item/custom/v2/component/geyser/GeyserThrowableComponent.java
//! Ported from: org/geysermc/geyser/item/custom/impl/GeyserBlockPlacerImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/GeyserChargeableImpl.java
//! Ported from: org/geysermc/geyser/item/custom/impl/GeyserThrowableComponentImpl.java

use crate::{
    item::custom::v2::component::{ItemDataComponent, Unit},
    util::Identifier,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeyserBlockPlacer {
    pub block: Identifier,
    pub use_block_icon: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct GeyserChargeable {
    pub max_draw_duration: f32,
    pub charge_on_draw: bool,
    pub ammunition: Vec<Identifier>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeyserThrowableComponent {
    pub do_swing_animation: bool,
}

impl GeyserBlockPlacer {
    pub fn new(block: Identifier, use_block_icon: bool) -> Self {
        Self { block, use_block_icon }
    }
}
impl GeyserChargeable {
    pub fn new(
        max_draw_duration: f32,
        charge_on_draw: bool,
        ammunition: Vec<Identifier>,
    ) -> Result<Self, &'static str> {
        if max_draw_duration < 0.0 {
            return Err("max draw duration must be non-negative");
        }
        let mut duplicate_check = std::collections::HashSet::new();
        if !ammunition.iter().all(|id| duplicate_check.insert(id.clone())) {
            return Err("ammunition must not contain duplicates");
        }
        Ok(Self { max_draw_duration, charge_on_draw, ammunition })
    }
}
impl GeyserThrowableComponent {
    pub fn new(do_swing_animation: bool) -> Self {
        Self { do_swing_animation }
    }
}

fn id(path: &str) -> Identifier {
    Identifier::new("geysermc", path).expect("valid Geyser component identifier")
}
pub fn chargeable() -> ItemDataComponent<GeyserChargeable> {
    ItemDataComponent::new(id("chargeable"), |_| true, false)
}
pub fn attack_damage() -> ItemDataComponent<i32> {
    ItemDataComponent::new(id("attack_damage"), |value| *value >= 0, false)
}
pub fn block_placer() -> ItemDataComponent<GeyserBlockPlacer> {
    ItemDataComponent::new(id("block_placer"), |_| true, false)
}
pub fn throwable() -> ItemDataComponent<GeyserThrowableComponent> {
    ItemDataComponent::new(id("throwable"), |_| true, false)
}
pub fn projectile() -> ItemDataComponent<Unit> {
    ItemDataComponent::new(id("projectile"), |_| true, false)
}
pub fn entity_placer() -> ItemDataComponent<Unit> {
    ItemDataComponent::new(id("entity_placer"), |_| true, false)
}
