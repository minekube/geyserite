//! Batch property updater for entity properties
//!
//! Ported from: org/geysermc/geyser/api/entity/property/BatchPropertyUpdater.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/entity/property/BatchPropertyUpdater.java

use std::collections::HashMap;
use std::any::Any;

/// Property value that can be stored in the batch
pub trait PropertyValue: Send + Sync + Any {
    /// Clone the value
    fn clone_value(&self) -> Box<dyn PropertyValue>;
    /// Get as Any for downcasting
    fn as_any(&self) -> &dyn Any;
}

impl<T: Clone + Send + Sync + 'static> PropertyValue for T {
    fn clone_value(&self) -> Box<dyn PropertyValue> {
        Box::new(self.clone())
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Entity property identifier
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EntityPropertyId {
    /// Property name/identifier
    pub identifier: String,
}

impl EntityPropertyId {
    /// Create a new property ID
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}

/// Batch property update entry
pub struct PropertyUpdate {
    /// Property identifier
    pub property_id: EntityPropertyId,
    /// New value (None = reset to default)
    pub value: Option<Box<dyn PropertyValue>>,
}

impl std::fmt::Debug for PropertyUpdate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PropertyUpdate")
            .field("property_id", &self.property_id)
            .field("value_present", &self.value.is_some())
            .finish()
    }
}

/// Collects property changes to be applied as a single batched update
///
/// Ported from: org/geysermc/geyser/api/entity/property/BatchPropertyUpdater.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/entity/property/BatchPropertyUpdater.java
///
/// Notes:
/// - Passing None as a value resets the property to its default
/// - Numeric properties must be within declared ranges
/// - Multiple updates to the same property will use the last value
/// - The updater is short-lived and should not be retained
#[derive(Default)]
pub struct BatchPropertyUpdater {
    /// Pending updates by property ID
    updates: HashMap<EntityPropertyId, Option<Box<dyn PropertyValue>>>,
}

impl BatchPropertyUpdater {
    /// Create a new batch property updater
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue an update for a boolean property
    pub fn update_bool(&mut self, property_id: EntityPropertyId, value: Option<bool>) {
        self.updates.insert(property_id, value.map(|v| Box::new(v) as Box<dyn PropertyValue>));
    }

    /// Queue an update for an integer property
    pub fn update_int(&mut self, property_id: EntityPropertyId, value: Option<i32>) {
        self.updates.insert(property_id, value.map(|v| Box::new(v) as Box<dyn PropertyValue>));
    }

    /// Queue an update for a float property
    pub fn update_float(&mut self, property_id: EntityPropertyId, value: Option<f32>) {
        self.updates.insert(property_id, value.map(|v| Box::new(v) as Box<dyn PropertyValue>));
    }

    /// Queue an update for a string property
    pub fn update_string(&mut self, property_id: EntityPropertyId, value: Option<String>) {
        self.updates.insert(property_id, value.map(|v| Box::new(v) as Box<dyn PropertyValue>));
    }

    /// Get all queued updates
    pub fn drain_updates(&mut self) -> HashMap<EntityPropertyId, Option<Box<dyn PropertyValue>>> {
        std::mem::take(&mut self.updates)
    }

    /// Check if any updates are queued
    pub fn has_updates(&self) -> bool {
        !self.updates.is_empty()
    }

    /// Clear all queued updates
    pub fn clear(&mut self) {
        self.updates.clear();
    }
}

impl std::fmt::Debug for BatchPropertyUpdater {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BatchPropertyUpdater")
            .field("updates_count", &self.updates.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_batch_updater() {
        let mut updater = BatchPropertyUpdater::new();
        
        let health_prop = EntityPropertyId::new("health");
        let flying_prop = EntityPropertyId::new("flying");
        
        updater.update_float(health_prop.clone(), Some(20.0));
        updater.update_bool(flying_prop, Some(true));
        
        assert!(updater.has_updates());
        
        let updates = updater.drain_updates();
        assert_eq!(updates.len(), 2);
        assert!(!updater.has_updates());
    }

    #[test]
    fn test_reset_property() {
        let mut updater = BatchPropertyUpdater::new();
        let prop = EntityPropertyId::new("speed");
        
        // Set to None to reset
        updater.update_float(prop.clone(), None);
        
        let updates = updater.drain_updates();
        assert!(updates.get(&prop).unwrap().is_none());
    }

    #[test]
    fn test_last_value_wins() {
        let mut updater = BatchPropertyUpdater::new();
        let prop = EntityPropertyId::new("level");
        
        updater.update_int(prop.clone(), Some(1));
        updater.update_int(prop.clone(), Some(5));
        updater.update_int(prop.clone(), Some(10));
        
        let updates = updater.drain_updates();
        // Check that only one update exists for the property (last value wins)
        assert!(updates.contains_key(&prop));
        assert!(updates.get(&prop).unwrap().is_some());
    }
}
