//! Predicate APIs used to select custom item definitions.
//!
//! Ported from: org/geysermc/geyser/api/predicate/DimensionPredicate.java
//! Ported from: org/geysermc/geyser/api/predicate/MatchPredicate.java
//! Ported from: org/geysermc/geyser/api/predicate/MinecraftPredicate.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/predicate

pub mod context;
pub mod item;

use std::any::Any;
use std::sync::Arc;

use crate::util::Identifier;

pub use context::{item::*, MinecraftPredicateContext};
pub use item::*;

/// The predicate-combination strategy for a custom item definition.
///
/// Ported from: org/geysermc/geyser/api/predicate/PredicateStrategy.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PredicateStrategy {
    #[default]
    And,
    Or,
}

/// Object-safe counterpart of Java's `MinecraftPredicate<ItemPredicateContext>`.
///
/// Java can retain a heterogeneous list through generic wildcards. Rust stores
/// the same predicates as trait objects, evaluated against the item context.
pub trait ItemPredicate: Send + Sync {
    fn test(&self, context: &dyn ItemPredicateContext) -> bool;

    /// The predicate itself if it is one that is provided, not a closure
    fn as_any(&self) -> Option<&dyn Any> {
        None
    }

    /// Whether both test the same, to find conflicts between items. Closures can't be compared.
    fn is_equal(&self, _other: &dyn ItemPredicate) -> bool {
        false
    }
}

impl<F> ItemPredicate for F
where
    F: Fn(&dyn ItemPredicateContext) -> bool + Send + Sync,
{
    fn test(&self, context: &dyn ItemPredicateContext) -> bool {
        self(context)
    }
}

pub type ItemPredicateRef = Arc<dyn ItemPredicate>;

/// A predicate that tests a generic Minecraft context.
pub trait MinecraftPredicate: Send + Sync {
    fn test(&self, context: &dyn MinecraftPredicateContext) -> bool;
}

/// Provider-backed dimension predicate surface.
pub trait DimensionPredicate: MinecraftPredicate {
    fn dimension(&self) -> &Identifier;
    fn negated(&self) -> bool;
}
