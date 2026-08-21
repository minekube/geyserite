//! Option holder for resource packs
//!
//! Ported from: org/geysermc/geyser/pack/option/OptionHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/option/OptionHolder.java

use geyserite_api::pack::option::ResourcePackOption;
use geyserite_api::pack::{ResourcePack, ResourcePackException, ResourcePackOptionType};
use std::any::Any;
use std::collections::HashMap;

/// Holds resource pack options by type
/// This uses type erasure (Box<dyn Any>) to store heterogeneous option types,
/// similar to Java's HashMap<Type, ResourcePackOption<?>>
#[derive(Debug)]
pub struct OptionHolder {
    options: HashMap<ResourcePackOptionType, Box<dyn Any + Send + Sync>>,
}

impl OptionHolder {
    pub fn new() -> Self {
        Self {
            options: HashMap::new(),
        }
    }

    /// Creates an OptionHolder with a default priority option
    /// Used when adding resource packs initially to ensure that a priority option is always set
    /// It is however NOT used for session-options, as then the "normal" prio might override
    /// the resource pack option
    pub fn with_priority<T: Any + Send + Sync>(
        option: T,
        option_type: ResourcePackOptionType,
    ) -> Self {
        let mut holder = Self::new();
        holder.options.insert(option_type, Box::new(option));
        holder
    }

    /// Adds an option to this holder (replaces if duplicate type exists)
    pub fn put<T: Any + Send + Sync>(&mut self, option_type: ResourcePackOptionType, option: T) {
        self.options.insert(option_type, Box::new(option));
    }

    /// Validates and adds multiple options to this holder
    ///
    /// # Arguments
    /// * `pack` - The resource pack to validate against
    /// * `options` - The options to validate and add
    ///
    /// # Errors
    /// Returns an error if validation fails for any option
    pub fn validate_and_add(
        &mut self,
        pack: &dyn ResourcePack,
        options: &[&dyn ResourcePackOption],
    ) -> Result<(), ResourcePackException> {
        for option in options {
            // Validate before adding
            option.validate(pack)?;

            // Java retains the typed ResourcePackOption object. Retain its typed value here so
            // priority, subpack, and URL-fallback options remain observable at session time.
            match option.option_type() {
                ResourcePackOptionType::Priority => {
                    let value = option.value_any().downcast_ref::<i32>().ok_or_else(|| {
                        ResourcePackException::new(
                            geyserite_api::pack::ResourcePackExceptionCause::InvalidPackOption,
                            "Priority option has an invalid value type".to_string(),
                        )
                    })?;
                    self.put(ResourcePackOptionType::Priority, *value);
                }
                ResourcePackOptionType::Subpack => {
                    let value = option.value_any().downcast_ref::<String>().ok_or_else(|| {
                        ResourcePackException::new(
                            geyserite_api::pack::ResourcePackExceptionCause::InvalidPackOption,
                            "Subpack option has an invalid value type".to_string(),
                        )
                    })?;
                    self.put(ResourcePackOptionType::Subpack, value.clone());
                }
                ResourcePackOptionType::Fallback => {
                    let value = option.value_any().downcast_ref::<bool>().ok_or_else(|| {
                        ResourcePackException::new(
                            geyserite_api::pack::ResourcePackExceptionCause::InvalidPackOption,
                            "Fallback option has an invalid value type".to_string(),
                        )
                    })?;
                    self.put(ResourcePackOptionType::Fallback, *value);
                }
            }
        }
        Ok(())
    }

    /// Gets an option value by type, with fallback logic:
    /// 1. Check session-specific options (if provided)
    /// 2. Check resource pack options
    /// 3. Return default value
    pub fn value_or_fallback<T: Clone + Any>(
        option_type: ResourcePackOptionType,
        session_pack_options: Option<&OptionHolder>,
        resource_pack_options: &OptionHolder,
        default_value: T,
    ) -> T {
        // First: check session's options if they exist
        if let Some(session_options) = session_pack_options {
            if let Some(option_any) = session_options.options.get(&option_type) {
                if let Some(option) = option_any.downcast_ref::<T>() {
                    return option.clone();
                }
            }
        }

        // Second: check the resource pack options
        if let Some(option_any) = resource_pack_options.options.get(&option_type) {
            if let Some(option) = option_any.downcast_ref::<T>() {
                return option.clone();
            }
        }

        // Finally: return default
        default_value
    }

    /// Gets an option by type with fallback logic
    pub fn option_by_type<'a>(
        option_type: ResourcePackOptionType,
        session_pack_options: Option<&'a OptionHolder>,
        resource_pack_options: &'a OptionHolder,
    ) -> Option<&'a Box<dyn Any + Send + Sync>> {
        // First: check session-specific options if they exist
        if let Some(session_options) = session_pack_options {
            if let Some(option) = session_options.options.get(&option_type) {
                return Some(option);
            }
        }

        // Second: check the default holder for the option, if it exists
        resource_pack_options.options.get(&option_type)
    }

    /// Removes an option by type
    pub fn remove(&mut self, option_type: ResourcePackOptionType) {
        self.options.remove(&option_type);
    }

    /// Returns the options of this holder as an immutable collection
    pub fn immutable_values(&self) -> Vec<&Box<dyn Any + Send + Sync>> {
        self.options.values().collect()
    }

    /// Returns the option types registered in this holder
    pub fn option_types(&self) -> Vec<ResourcePackOptionType> {
        self.options.keys().copied().collect()
    }

    /// Returns the options of this option holder, with fallbacks to options of default values
    /// if they're not already overridden here
    pub fn immutable_values_with_fallback<'a>(
        &'a self,
        default_values: &'a OptionHolder,
    ) -> HashMap<ResourcePackOptionType, &'a Box<dyn Any + Send + Sync>> {
        let mut combined_options = HashMap::new();

        // Add options from this holder
        for (key, value) in &self.options {
            combined_options.insert(*key, value);
        }

        // Add options from default values if not already overridden
        for (key, value) in &default_values.options {
            combined_options.entry(*key).or_insert(value);
        }

        combined_options
    }

    /// Gets an option by type
    pub fn get<T: Any>(&self, option_type: ResourcePackOptionType) -> Option<&T> {
        self.options
            .get(&option_type)
            .and_then(|any| any.downcast_ref::<T>())
    }

    /// Checks if this holder contains an option of the given type
    pub fn contains_key(&self, option_type: ResourcePackOptionType) -> bool {
        self.options.contains_key(&option_type)
    }
}

impl Clone for OptionHolder {
    fn clone(&self) -> Self {
        let mut cloned = Self::new();
        for (option_type, value) in &self.options {
            match option_type {
                ResourcePackOptionType::Priority => {
                    if let Some(value) = value.downcast_ref::<i32>() {
                        cloned.put(*option_type, *value);
                    }
                }
                ResourcePackOptionType::Subpack => {
                    if let Some(value) = value.downcast_ref::<String>() {
                        cloned.put(*option_type, value.clone());
                    }
                }
                ResourcePackOptionType::Fallback => {
                    if let Some(value) = value.downcast_ref::<bool>() {
                        cloned.put(*option_type, *value);
                    }
                }
            }
        }
        cloned
    }
}

impl Default for OptionHolder {
    fn default() -> Self {
        Self::new()
    }
}
