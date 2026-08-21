//! Contexts supplied while evaluating Minecraft predicates.
//!
//! Ported from: org/geysermc/geyser/api/predicate/context/MinecraftPredicateContext.java

pub mod item;

use crate::util::Identifier;

pub trait MinecraftPredicateContext: Send + Sync {
    fn dimension(&self) -> &Identifier;
}
