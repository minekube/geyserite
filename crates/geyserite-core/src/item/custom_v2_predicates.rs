//! Concrete custom-item predicate implementations.
//!
//! Ported from: org/geysermc/geyser/item/custom/impl/predicates/

use geyserite_api::{
    ChargeType, ChargeTypePredicate, CustomModelDataFlagPredicate,
    CustomModelDataStringPredicate, HasComponentPredicate, Identifier, ItemPredicate,
    ItemPredicateContext, RangeDispatchPredicate, RangeDispatchProperty,
    TrimMaterialPredicate,
};

#[derive(Debug, Clone, PartialEq, Eq)] pub struct GeyserChargeTypePredicate { pub charge_type: ChargeType, pub negated: bool }
impl ItemPredicate for GeyserChargeTypePredicate { fn test(&self, context: &dyn ItemPredicateContext) -> bool { self.negated != context.charged_projectiles().iter().any(|projectile| projectile.charge_type() == self.charge_type) } }
impl ChargeTypePredicate for GeyserChargeTypePredicate { fn charge_type(&self) -> ChargeType { self.charge_type } fn negated(&self) -> bool { self.negated } }

#[derive(Debug, Clone, PartialEq, Eq)] pub struct GeyserFlagPredicate { pub index: usize, pub negated: bool }
impl ItemPredicate for GeyserFlagPredicate { fn test(&self, context: &dyn ItemPredicateContext) -> bool { self.negated != context.custom_model_data_flag(self.index) } }
impl CustomModelDataFlagPredicate for GeyserFlagPredicate { fn index(&self) -> usize { self.index } fn negated(&self) -> bool { self.negated } }

#[derive(Debug, Clone, PartialEq, Eq)] pub struct GeyserStringPredicate { pub string: Option<String>, pub index: usize, pub negated: bool }
impl ItemPredicate for GeyserStringPredicate { fn test(&self, context: &dyn ItemPredicateContext) -> bool { self.negated != (self.string.as_deref() == context.custom_model_data_string(self.index)) } }
impl CustomModelDataStringPredicate for GeyserStringPredicate { fn string(&self) -> Option<&str> { self.string.as_deref() } fn index(&self) -> usize { self.index } fn negated(&self) -> bool { self.negated } }

#[derive(Debug, Clone, PartialEq, Eq)] pub struct GeyserHasComponentPredicate { pub component: Identifier, pub negated: bool }
impl ItemPredicate for GeyserHasComponentPredicate { fn test(&self, context: &dyn ItemPredicateContext) -> bool { self.negated != context.components().contains(&self.component) } }
impl HasComponentPredicate for GeyserHasComponentPredicate { fn component(&self) -> &Identifier { &self.component } fn negated(&self) -> bool { self.negated } }

#[derive(Debug, Clone, PartialEq, Eq)] pub struct GeyserTrimMaterialPredicate { pub trim_material: Identifier, pub negated: bool }
impl ItemPredicate for GeyserTrimMaterialPredicate { fn test(&self, context: &dyn ItemPredicateContext) -> bool { self.negated != (context.trim_material() == Some(&self.trim_material)) } }
impl TrimMaterialPredicate for GeyserTrimMaterialPredicate { fn trim_material(&self) -> &Identifier { &self.trim_material } fn negated(&self) -> bool { self.negated } }

#[derive(Debug, Clone, PartialEq)] pub struct GeyserRangeDispatchPredicate { pub property: RangeDispatchProperty, pub threshold: f64, pub index: usize, pub normalized: bool, pub negated: bool }
impl ItemPredicate for GeyserRangeDispatchPredicate {
    fn test(&self, context: &dyn ItemPredicateContext) -> bool {
        let (value, maximum) = match self.property {
            RangeDispatchProperty::BundleFullness => (context.bundle_fullness() as f64, None),
            RangeDispatchProperty::Damage => (context.damage() as f64, Some(context.max_damage() as f64)),
            RangeDispatchProperty::Count => (context.count() as f64, Some(context.max_stack_size() as f64)),
            RangeDispatchProperty::CustomModelData => (context.custom_model_data_float(self.index) as f64, None),
        };
        let value = if self.normalized { let Some(maximum) = maximum.filter(|maximum| *maximum != 0.0) else { return false; }; value / maximum } else { value };
        if self.negated { value < self.threshold } else { value >= self.threshold }
    }
}
impl RangeDispatchPredicate for GeyserRangeDispatchPredicate { fn property(&self) -> RangeDispatchProperty { self.property } fn threshold(&self) -> f64 { self.threshold } fn index(&self) -> usize { self.index } fn normalized(&self) -> bool { self.normalized } fn negated(&self) -> bool { self.negated } }
