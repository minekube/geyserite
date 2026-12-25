//! Predicates that decide which custom item is shown for a Java item
//!
//! Ported from: org/geysermc/geyser/impl/GeyserDimensionPredicate.java
//! Ported from: org/geysermc/geyser/item/custom/impl/predicates/GeyserChargeTypePredicate.java
//! Ported from: org/geysermc/geyser/item/custom/impl/predicates/GeyserCustomModelDataPredicate.java
//! Ported from: org/geysermc/geyser/item/custom/impl/predicates/GeyserHasComponentPredicate.java
//! Ported from: org/geysermc/geyser/item/custom/impl/predicates/GeyserRangeDispatchPredicate.java
//! Ported from: org/geysermc/geyser/item/custom/impl/predicates/GeyserTrimMaterialPredicate.java

use std::any::Any;

use geyserite_api::{
    ChargeType, ChargeTypePredicate, CustomModelDataFlagPredicate, CustomModelDataStringPredicate,
    HasComponentPredicate, Identifier, ItemPredicate, ItemPredicateContext, RangeDispatchPredicate,
    RangeDispatchProperty, TrimMaterialPredicate,
};

/// Predicates that are equal if all their fields are
macro_rules! item_predicate {
    ($name:ident, |$this:ident, $context:ident| $test:expr) => {
        impl ItemPredicate for $name {
            fn test(&self, $context: &dyn ItemPredicateContext) -> bool {
                let $this = self;
                $test
            }

            fn as_any(&self) -> Option<&dyn Any> {
                Some(self)
            }

            fn is_equal(&self, other: &dyn ItemPredicate) -> bool {
                other.as_any().and_then(<dyn Any>::downcast_ref) == Some(self)
            }
        }
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeyserDimensionPredicate {
    pub dimension: Identifier,
    pub negated: bool,
}

item_predicate!(GeyserDimensionPredicate, |this, context| {
    this.negated != (*context.dimension() == this.dimension)
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeyserChargeTypePredicate {
    pub charge_type: ChargeType,
    pub negated: bool,
}

item_predicate!(GeyserChargeTypePredicate, |this, context| {
    let mut projectiles = context.charged_projectiles().iter();
    this.negated != projectiles.any(|projectile| projectile.charge_type() == this.charge_type)
});

impl ChargeTypePredicate for GeyserChargeTypePredicate {
    fn charge_type(&self) -> ChargeType {
        self.charge_type
    }
    fn negated(&self) -> bool {
        self.negated
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeyserFlagPredicate {
    pub index: usize,
    pub negated: bool,
}

item_predicate!(GeyserFlagPredicate, |this, context| {
    this.negated != context.custom_model_data_flag(this.index)
});

impl CustomModelDataFlagPredicate for GeyserFlagPredicate {
    fn index(&self) -> usize {
        self.index
    }
    fn negated(&self) -> bool {
        self.negated
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeyserStringPredicate {
    pub string: Option<String>,
    pub index: usize,
    pub negated: bool,
}

item_predicate!(GeyserStringPredicate, |this, context| {
    this.negated != (this.string.as_deref() == context.custom_model_data_string(this.index))
});

impl CustomModelDataStringPredicate for GeyserStringPredicate {
    fn string(&self) -> Option<&str> {
        self.string.as_deref()
    }
    fn index(&self) -> usize {
        self.index
    }
    fn negated(&self) -> bool {
        self.negated
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeyserHasComponentPredicate {
    pub component: Identifier,
    pub negated: bool,
}

item_predicate!(GeyserHasComponentPredicate, |this, context| {
    this.negated != context.components().contains(&this.component)
});

impl HasComponentPredicate for GeyserHasComponentPredicate {
    fn component(&self) -> &Identifier {
        &self.component
    }
    fn negated(&self) -> bool {
        self.negated
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeyserTrimMaterialPredicate {
    pub trim_material: Identifier,
    pub negated: bool,
}

item_predicate!(GeyserTrimMaterialPredicate, |this, context| {
    this.negated != (context.trim_material() == Some(&this.trim_material))
});

impl TrimMaterialPredicate for GeyserTrimMaterialPredicate {
    fn trim_material(&self) -> &Identifier {
        &self.trim_material
    }
    fn negated(&self) -> bool {
        self.negated
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeyserRangeDispatchPredicate {
    pub property: RangeDispatchProperty,
    pub threshold: f64,
    pub index: usize,
    pub normalized: bool,
    pub negated: bool,
}

impl GeyserRangeDispatchPredicate {
    pub fn new(property: RangeDispatchProperty, threshold: f64) -> Self {
        Self { property, threshold, index: 0, normalized: false, negated: false }
    }

    /// Whether only the thresholds of both can differ
    pub fn is_similar(&self, other: &Self) -> bool {
        self.property == other.property
            && self.index == other.index
            && self.normalized == other.normalized
            && self.negated == other.negated
    }
}

item_predicate!(GeyserRangeDispatchPredicate, |this, context| {
    let (value, maximum) = match this.property {
        RangeDispatchProperty::BundleFullness => (f64::from(context.bundle_fullness()), 0),
        RangeDispatchProperty::Damage => (f64::from(context.damage()), context.max_damage()),
        RangeDispatchProperty::Count => (f64::from(context.count()), context.max_stack_size()),
        RangeDispatchProperty::CustomModelData => {
            (f64::from(context.custom_model_data_float(this.index)), 0)
        }
    };
    if this.normalized && maximum == 0 {
        return false;
    }
    let value = if this.normalized { value / f64::from(maximum) } else { value };
    if this.negated { value < this.threshold } else { value >= this.threshold }
});

impl RangeDispatchPredicate for GeyserRangeDispatchPredicate {
    fn property(&self) -> RangeDispatchProperty {
        self.property
    }
    fn threshold(&self) -> f64 {
        self.threshold
    }
    fn index(&self) -> usize {
        self.index
    }
    fn normalized(&self) -> bool {
        self.normalized
    }
    fn negated(&self) -> bool {
        self.negated
    }
}
