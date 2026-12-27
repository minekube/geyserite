//! Standard custom-item predicate descriptors.
//!
//! Ported from: org/geysermc/geyser/api/predicate/item/ChargeTypePredicate.java
//! Ported from: org/geysermc/geyser/api/predicate/item/CustomModelDataPredicate.java
//! Ported from: org/geysermc/geyser/api/predicate/item/HasComponentPredicate.java
//! Ported from: org/geysermc/geyser/api/predicate/item/ItemMatchPredicate.java
//! Ported from: org/geysermc/geyser/api/predicate/item/ItemRangeDispatchPredicate.java
//! Ported from: org/geysermc/geyser/api/predicate/item/RangeDispatchPredicate.java
//! Ported from: org/geysermc/geyser/api/predicate/item/TrimMaterialPredicate.java
//! Ported from: org/geysermc/geyser/item/custom/impl/predicates/GeyserChargedProjectile.java

use std::any::Any;
use std::sync::Arc;

use super::{ItemPredicate, ItemPredicateContext, ItemPredicateRef};
use crate::{predicate::context::item::ChargeType, util::Identifier};

/// Predicates without any options
///
/// Ported from: org/geysermc/geyser/api/predicate/item/ItemConditionPredicate.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemConditionPredicate {
    Unbreakable,
    Damageable,
    Broken,
    Damaged,
    FishingRodCast,
}

impl ItemConditionPredicate {
    /// Like in Java, a negated condition is never equal to another one
    pub fn negate(self) -> ItemPredicateRef {
        Arc::new(move |context: &dyn ItemPredicateContext| !self.test(context))
    }
}

impl ItemPredicate for ItemConditionPredicate {
    fn test(&self, context: &dyn ItemPredicateContext) -> bool {
        let damageable = || !context.unbreakable() && context.max_damage() > 0;
        match self {
            Self::Unbreakable => context.unbreakable(),
            Self::Damageable => damageable(),
            Self::Broken => damageable() && context.damage() >= context.max_damage() - 1,
            Self::Damaged => damageable() && context.damage() >= 0,
            Self::FishingRodCast => context.has_fishing_rod_cast(),
        }
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }

    fn is_equal(&self, other: &dyn ItemPredicate) -> bool {
        other.as_any().and_then(<dyn Any>::downcast_ref) == Some(self)
    }
}

pub trait ChargeTypePredicate {
    fn charge_type(&self) -> ChargeType;
    fn negated(&self) -> bool;
}
pub trait HasComponentPredicate {
    fn component(&self) -> &Identifier;
    fn negated(&self) -> bool;
}
pub trait TrimMaterialPredicate {
    fn trim_material(&self) -> &Identifier;
    fn negated(&self) -> bool;
}

pub trait CustomModelDataFlagPredicate {
    fn index(&self) -> usize;
    fn negated(&self) -> bool;
}
pub trait CustomModelDataStringPredicate {
    fn string(&self) -> Option<&str>;
    fn index(&self) -> usize;
    fn negated(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RangeDispatchProperty {
    BundleFullness,
    Damage,
    Count,
    CustomModelData,
}

pub trait RangeDispatchPredicate {
    fn property(&self) -> RangeDispatchProperty;
    fn threshold(&self) -> f64;
    fn index(&self) -> usize;
    fn normalized(&self) -> bool;
    fn negated(&self) -> bool;
}
