//! The conditions of a custom item in a mappings file
//!
//! Ported from: org/geysermc/geyser/registry/mappings/predicate/ItemConditionProperty.java
//! Ported from: org/geysermc/geyser/registry/mappings/predicate/ItemMatchProperty.java
//! Ported from: org/geysermc/geyser/registry/mappings/predicate/ItemRangeDispatchProperty.java

use std::sync::Arc;

use geyserite_api::{ChargeType, ItemConditionPredicate, ItemPredicateRef, RangeDispatchProperty};
use serde_json::Value;

use super::util::node_reader::{
    boolean, double, identifier, index, non_empty_string, one_of, string, MappingResult, Node,
};
use crate::item::{
    GeyserChargeTypePredicate, GeyserDimensionPredicate, GeyserFlagPredicate,
    GeyserHasComponentPredicate, GeyserRangeDispatchPredicate, GeyserStringPredicate,
    GeyserTrimMaterialPredicate,
};

#[derive(Clone, Copy)]
enum ConditionProperty {
    Condition(ItemConditionPredicate),
    CustomModelData,
    HasComponent,
}

#[derive(Clone, Copy)]
enum MatchProperty {
    ChargeType,
    TrimMaterial,
    ContextDimension,
    CustomModelData,
}

const CONDITION_PROPERTIES: &[(&str, ConditionProperty)] = &[
    ("broken", ConditionProperty::Condition(ItemConditionPredicate::Broken)),
    ("damaged", ConditionProperty::Condition(ItemConditionPredicate::Damaged)),
    ("custom_model_data", ConditionProperty::CustomModelData),
    ("has_component", ConditionProperty::HasComponent),
    ("fishing_rod_cast", ConditionProperty::Condition(ItemConditionPredicate::FishingRodCast)),
];

const MATCH_PROPERTIES: &[(&str, MatchProperty)] = &[
    ("charge_type", MatchProperty::ChargeType),
    ("trim_material", MatchProperty::TrimMaterial),
    ("context_dimension", MatchProperty::ContextDimension),
    ("custom_model_data", MatchProperty::CustomModelData),
];

const RANGE_DISPATCH_PROPERTIES: &[(&str, RangeDispatchProperty)] = &[
    ("bundle_fullness", RangeDispatchProperty::BundleFullness),
    ("damage", RangeDispatchProperty::Damage),
    ("count", RangeDispatchProperty::Count),
    ("custom_model_data", RangeDispatchProperty::CustomModelData),
];

const CHARGE_TYPES: &[(&str, ChargeType)] =
    &[("arrow", ChargeType::Arrow), ("rocket", ChargeType::Rocket)];

/// Ported from: `SingleDefinitionReader.readPredicate`
pub fn read_predicate(value: &Value, definition: &Node) -> MappingResult<ItemPredicateRef> {
    let node = definition.inside(value, "predicate");
    let kind = node.required("type", non_empty_string)?;
    let node = definition.inside(value, format!("{kind} predicate"));
    match kind.as_str() {
        "condition" => read_condition(&node),
        "match" => read_match(&node),
        "range_dispatch" => read_range_dispatch(&node),
        _ => Err(node.error("reading predicate", &format!("unknown predicate type {kind}"))),
    }
}

fn read_condition(node: &Node) -> MappingResult<ItemPredicateRef> {
    let property =
        node.required("property", one_of("ItemConditionProperty", CONDITION_PROPERTIES))?;
    let negated = !node.optional("expected", boolean)?.unwrap_or(true);
    Ok(match property {
        ConditionProperty::Condition(condition) if negated => condition.negate(),
        ConditionProperty::Condition(condition) => Arc::new(condition),
        ConditionProperty::CustomModelData => {
            Arc::new(GeyserFlagPredicate { index: read_index(node)?, negated })
        }
        ConditionProperty::HasComponent => {
            let component = node.required("component", identifier)?;
            Arc::new(GeyserHasComponentPredicate { component, negated })
        }
    })
}

fn read_match(node: &Node) -> MappingResult<ItemPredicateRef> {
    let negated = false;
    let property = node.required("property", one_of("ItemMatchProperty", MATCH_PROPERTIES))?;
    Ok(match property {
        MatchProperty::ChargeType => {
            let charge_type = node.required("value", one_of("ChargeType", CHARGE_TYPES))?;
            Arc::new(GeyserChargeTypePredicate { charge_type, negated })
        }
        MatchProperty::TrimMaterial => {
            let trim_material = node.required("value", identifier)?;
            Arc::new(GeyserTrimMaterialPredicate { trim_material, negated })
        }
        MatchProperty::ContextDimension => {
            let dimension = node.required("value", identifier)?;
            Arc::new(GeyserDimensionPredicate { dimension, negated })
        }
        MatchProperty::CustomModelData => {
            let index = read_index(node)?;
            let string = Some(node.required("value", string)?);
            Arc::new(GeyserStringPredicate { string, index, negated })
        }
    })
}

fn read_range_dispatch(node: &Node) -> MappingResult<ItemPredicateRef> {
    let property =
        node.required("property", one_of("ItemRangeDispatchProperty", RANGE_DISPATCH_PROPERTIES))?;
    let index = match property {
        RangeDispatchProperty::CustomModelData => read_index(node)?,
        _ => 0,
    };
    // Java's resource packs scale the value of the item, here it is the threshold
    let threshold =
        node.required("threshold", double)? / node.optional("scale", double)?.unwrap_or(1.0);
    let normalized = match property {
        RangeDispatchProperty::Damage | RangeDispatchProperty::Count => {
            node.optional("normalize", boolean)?.unwrap_or(false)
        }
        _ => false,
    };
    // The threshold has the type of the value it is compared with
    let threshold = match property {
        RangeDispatchProperty::Damage | RangeDispatchProperty::Count if !normalized => {
            f64::from(threshold as i32)
        }
        RangeDispatchProperty::CustomModelData => f64::from(threshold as f32),
        _ => threshold,
    };
    let predicate = GeyserRangeDispatchPredicate::new(property, threshold);
    Ok(Arc::new(GeyserRangeDispatchPredicate { index, normalized, ..predicate }))
}

fn read_index(node: &Node) -> MappingResult<usize> {
    Ok(node.optional("index", index)?.unwrap_or(0))
}
