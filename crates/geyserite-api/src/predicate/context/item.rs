//! Item-specific predicate context types.
//!
//! Ported from:
//! - org/geysermc/geyser/api/predicate/context/item/ItemPredicateContext.java
//! - org/geysermc/geyser/api/predicate/context/item/ChargedProjectile.java

use crate::{predicate::context::MinecraftPredicateContext, util::Identifier};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChargeType {
    Arrow,
    Rocket,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChargedProjectile {
    charge_type: ChargeType,
    count: u32,
}

impl ChargedProjectile {
    pub fn new(charge_type: ChargeType, count: u32) -> Result<Self, &'static str> {
        if count == 0 {
            return Err("charged projectile count must be positive");
        }
        Ok(Self { charge_type, count })
    }

    pub fn charge_type(&self) -> ChargeType {
        self.charge_type
    }
    pub fn count(&self) -> u32 {
        self.count
    }
}

/// Runtime item view used by custom-item predicates.
pub trait ItemPredicateContext: MinecraftPredicateContext {
    fn count(&self) -> i32;
    fn max_stack_size(&self) -> i32;
    fn damage(&self) -> i32;
    fn max_damage(&self) -> i32;
    fn has_fishing_rod_cast(&self) -> bool;
    fn unbreakable(&self) -> bool;
    fn bundle_fullness(&self) -> f32;
    fn trim_material(&self) -> Option<&Identifier>;
    fn charged_projectiles(&self) -> &[ChargedProjectile];
    fn components(&self) -> &[Identifier];
    fn custom_model_data_flag(&self, index: usize) -> bool;
    fn custom_model_data_string(&self, index: usize) -> Option<&str>;
    fn custom_model_data_float(&self, index: usize) -> f32;
}
