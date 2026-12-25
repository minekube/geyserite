//! The custom items of a Bedrock version, in the order in which they are tried
//!
//! Ported from: org/geysermc/geyser/item/GeyserCustomMappingData.java

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

use geyserite_api::{CustomItemDefinition, Identifier, ItemPredicateRef};

use super::custom_v2_predicates::GeyserRangeDispatchPredicate;

/// A custom item and its id in one Bedrock version
#[derive(Clone)]
pub struct GeyserCustomMappingData {
    pub definition: Arc<dyn CustomItemDefinition>,
    pub runtime_id: i32,
}

impl std::fmt::Debug for GeyserCustomMappingData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}={}", self.definition.bedrock_identifier(), self.runtime_id)
    }
}

/// The custom items that can take the place of one Java item
#[derive(Debug, Clone, Default)]
pub struct CustomItems {
    by_model: HashMap<Identifier, Vec<GeyserCustomMappingData>>,
    /// Whether some of them are from the first mappings format. Those only know the vanilla model,
    /// but some servers use them and also send other models.
    ///
    /// Ported from: `ItemMapping.containsV1Mappings`
    pub contains_old_items: bool,
}

impl CustomItems {
    pub fn insert(&mut self, item: GeyserCustomMappingData) {
        self.contains_old_items |= item.definition.old_item().is_some();
        let items = self.by_model.entry(item.definition.model().clone()).or_default();
        let index = items
            .iter()
            .position(|other| compare(item.definition.as_ref(), other.definition.as_ref()).is_lt());
        items.insert(index.unwrap_or(items.len()), item);
    }

    /// Those of a model, the first one that matches has to be used
    pub fn of_model(&self, model: &Identifier) -> &[GeyserCustomMappingData] {
        self.by_model.get(model).map_or(&[], Vec::as_slice)
    }

    pub fn iter(&self) -> impl Iterator<Item = &GeyserCustomMappingData> {
        self.by_model.values().flatten()
    }
}

/// Which of two items with the same model is tried first. This is less if it is the first one.
///
/// Ported from: `ItemRegistryPopulator.CustomItemDefinitionComparator`
fn compare(first: &dyn CustomItemDefinition, second: &dyn CustomItemDefinition) -> Ordering {
    let predicates = |definition: &dyn CustomItemDefinition| definition.predicates().len();
    second
        .priority()
        .cmp(&first.priority())
        .then_with(|| predicates(second).cmp(&predicates(first)))
        .then_with(|| compare_thresholds(first.predicates(), second.predicates()))
        .then_with(|| {
            let identifiers = (first.bedrock_identifier(), second.bedrock_identifier());
            identifiers.0.to_string().cmp(&identifiers.1.to_string())
        })
}

/// The highest threshold comes first, or the lowest one if the predicate is negated
fn compare_thresholds(first: &[ItemPredicateRef], second: &[ItemPredicateRef]) -> Ordering {
    let ranges = |predicates: &'_ [ItemPredicateRef]| -> Vec<GeyserRangeDispatchPredicate> {
        let ranges = predicates.iter().filter_map(|it| it.as_any()?.downcast_ref().cloned());
        ranges.collect()
    };
    let second = ranges(second);
    for range in ranges(first) {
        let Some(other) = second.iter().find(|other| other.is_similar(&range)) else { continue };
        let order = other.threshold.partial_cmp(&range.threshold).unwrap_or(Ordering::Equal);
        if order.is_ne() {
            return if range.negated { order.reverse() } else { order };
        }
    }
    Ordering::Equal
}

#[cfg(test)]
mod tests {
    use geyserite_api::{CustomItemDefinitionBuilder, RangeDispatchProperty};

    use super::*;
    use crate::item::custom_v2::GeyserCustomItemDefinitionBuilder;
    use crate::item::GeyserFlagPredicate;

    fn order(items: Vec<(&str, i32, Vec<ItemPredicateRef>)>) -> Vec<String> {
        let model = Identifier::parse("my_pack:wand").unwrap();
        let mut sorted = CustomItems::default();
        for (name, priority, predicates) in items {
            let identifier = Identifier::new("my_pack", name).unwrap();
            let mut builder = GeyserCustomItemDefinitionBuilder::new(identifier, model.clone());
            builder.priority(priority);
            for predicate in predicates {
                builder.predicate(predicate);
            }
            let definition = Box::new(builder).build().unwrap();
            sorted.insert(GeyserCustomMappingData { definition, runtime_id: 1 });
        }
        let items = sorted.of_model(&model).iter();
        items.map(|item| item.definition.bedrock_identifier().path().to_string()).collect()
    }

    fn range(threshold: f64) -> GeyserRangeDispatchPredicate {
        GeyserRangeDispatchPredicate::new(RangeDispatchProperty::CustomModelData, threshold)
    }

    #[test]
    fn the_highest_threshold_is_first() {
        let item = |name, threshold| (name, 0, vec![Arc::new(range(threshold)) as ItemPredicateRef]);
        let order = order(vec![item("a", 1.0), item("c", 30.0), item("d", 200.0), item("b", 30.0)]);
        assert_eq!(order, ["d", "b", "c", "a"]);
    }

    #[test]
    fn negated_thresholds_are_the_other_way_around() {
        let item = |name, threshold| {
            let predicate = GeyserRangeDispatchPredicate { negated: true, ..range(threshold) };
            (name, 0, vec![Arc::new(predicate) as ItemPredicateRef])
        };
        assert_eq!(order(vec![item("a", 5.0), item("b", 1.0), item("c", 3.0)]), ["b", "c", "a"]);
    }

    #[test]
    fn priority_and_the_number_of_predicates_are_more_important() {
        let flag = |index| Arc::new(GeyserFlagPredicate { index, negated: false }) as ItemPredicateRef;
        let other_index = GeyserRangeDispatchPredicate { index: 1, ..range(9.0) };
        let items = vec![
            ("none", 0, vec![]),
            ("two", 0, vec![flag(0), flag(1)]),
            ("high", 0, vec![Arc::new(range(100.0))]),
            // Thresholds of different values can't be compared
            ("a_other", 0, vec![Arc::new(other_index)]),
            ("important", 5, vec![]),
            ("unimportant", -1, vec![flag(0), flag(1), flag(2)]),
        ];
        let expected = ["important", "two", "a_other", "high", "none", "unimportant"];
        assert_eq!(order(items), expected);
    }
}
