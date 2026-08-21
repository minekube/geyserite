//! Standard custom-item predicate descriptors.
//!
//! Ported from: org/geysermc/geyser/api/predicate/item/

use crate::{predicate::context::item::ChargeType, util::Identifier};

pub trait ChargeTypePredicate { fn charge_type(&self) -> ChargeType; fn negated(&self) -> bool; }
pub trait HasComponentPredicate { fn component(&self) -> &Identifier; fn negated(&self) -> bool; }
pub trait TrimMaterialPredicate { fn trim_material(&self) -> &Identifier; fn negated(&self) -> bool; }

pub trait CustomModelDataFlagPredicate { fn index(&self) -> usize; fn negated(&self) -> bool; }
pub trait CustomModelDataStringPredicate { fn string(&self) -> Option<&str>; fn index(&self) -> usize; fn negated(&self) -> bool; }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RangeDispatchProperty { BundleFullness, Damage, Count, CustomModelData }

pub trait RangeDispatchPredicate {
    fn property(&self) -> RangeDispatchProperty;
    fn threshold(&self) -> f64;
    fn index(&self) -> usize;
    fn normalized(&self) -> bool;
    fn negated(&self) -> bool;
}
