//! Typed item-data component definitions for custom item v2.
//!
//! Ported from:
//! - org/geysermc/geyser/api/item/custom/v2/component/ItemDataComponent.java
//! - org/geysermc/geyser/api/item/custom/v2/component/ItemDataComponentMap.java
//! - org/geysermc/geyser/item/custom/impl/ItemDataComponentImpl.java
//! - org/geysermc/geyser/api/util/Unit.java

use std::{any::Any, collections::HashMap, sync::Arc};

use crate::util::Identifier;

pub type ComponentValue = Arc<dyn Any + Send + Sync>;

/// A typed component key. Equality is intentionally identifier-based: Java's
/// component map treats a canonical registered component as its key.
#[derive(Clone)]
pub struct ItemDataComponent<T> {
    identifier: Identifier,
    vanilla: bool,
    validator: Arc<dyn Fn(&T) -> bool + Send + Sync>,
}

impl<T> std::fmt::Debug for ItemDataComponent<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemDataComponent")
            .field("identifier", &self.identifier)
            .field("vanilla", &self.vanilla)
            .finish()
    }
}

impl<T> ItemDataComponent<T> {
    pub fn new(identifier: Identifier, validator: impl Fn(&T) -> bool + Send + Sync + 'static, vanilla: bool) -> Self {
        Self { identifier, vanilla, validator: Arc::new(validator) }
    }
    pub fn identifier(&self) -> &Identifier {
        &self.identifier
    }
    pub fn vanilla(&self) -> bool {
        self.vanilla
    }
    pub fn validates(&self, value: &T) -> bool {
        (self.validator)(value)
    }
}

/// Heterogeneous item component map with typed reads matching Java's API.
#[derive(Default, Clone)]
pub struct ItemDataComponentMap {
    values: HashMap<Identifier, ComponentValue>,
}

impl std::fmt::Debug for ItemDataComponentMap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemDataComponentMap").field("keys", &self.values.keys().collect::<Vec<_>>()).finish()
    }
}

impl ItemDataComponentMap {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get<T: Any + Send + Sync>(&self, component: &ItemDataComponent<T>) -> Option<&T> {
        self.values.get(component.identifier()).and_then(|value| value.downcast_ref::<T>())
    }
    pub fn get_or<T: Any + Clone + Send + Sync>(&self, component: &ItemDataComponent<T>, fallback: T) -> T {
        self.get(component).cloned().unwrap_or(fallback)
    }
    pub fn insert<T: Any + Send + Sync>(&mut self, component: &ItemDataComponent<T>, value: T) -> Result<(), String> {
        if !component.validates(&value) {
            return Err(format!("invalid value for component {}", component.identifier()));
        }
        self.values.insert(component.identifier().clone(), Arc::new(value));
        Ok(())
    }
    pub fn key_set(&self) -> impl Iterator<Item = &Identifier> {
        self.values.keys()
    }
    pub fn contains_identifier(&self, identifier: &Identifier) -> bool {
        self.values.contains_key(identifier)
    }
    pub fn raw_value(&self, identifier: &Identifier) -> Option<&ComponentValue> {
        self.values.get(identifier)
    }
    /// Inserts a pre-validated value at the provider boundary.
    pub fn insert_raw(&mut self, identifier: Identifier, value: ComponentValue) {
        self.values.insert(identifier, value);
    }
}

/// Zero-sized helper used by the Geyser marker components.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unit;

pub mod geyser;
pub mod java;
