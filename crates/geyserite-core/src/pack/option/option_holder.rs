//! The options of a resource pack
//!
//! Ported from: org/geysermc/geyser/pack/option/OptionHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/option/OptionHolder.java

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

use geyserite_api::pack::option::{PriorityOption, ResourcePackOption};
use geyserite_api::pack::{ResourcePack, ResourcePackException, ResourcePackOptionType};

/// One option of each type
#[derive(Clone, Default)]
pub struct OptionHolder(HashMap<ResourcePackOptionType, Arc<dyn ResourcePackOption>>);

impl OptionHolder {
    /// The options a pack starts with. The options of a session start empty, as they would
    /// override those of the pack.
    pub fn with_priority(option: PriorityOption) -> Self {
        Self(HashMap::from([(ResourcePackOptionType::Priority, Arc::new(option) as _)]))
    }

    /// Adds options until one doesn't fit the pack
    pub fn validate_and_add(
        &mut self,
        pack: &dyn ResourcePack,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException> {
        for option in options {
            option.validate(pack)?;
            self.0.insert(option.option_type(), Arc::from(option));
        }
        Ok(())
    }

    pub fn get(&self, option_type: ResourcePackOptionType) -> Option<&dyn ResourcePackOption> {
        self.0.get(&option_type).map(Arc::as_ref)
    }

    /// The option of the session, or else of the pack
    pub fn option_by_type<'a>(
        option_type: ResourcePackOptionType,
        session: Option<&'a OptionHolder>,
        pack: &'a OptionHolder,
    ) -> Option<&'a dyn ResourcePackOption> {
        session.and_then(|options| options.get(option_type)).or_else(|| pack.get(option_type))
    }

    pub fn value_or_fallback<T: Clone + Any>(
        option_type: ResourcePackOptionType,
        session: Option<&OptionHolder>,
        pack: &OptionHolder,
        default: T,
    ) -> T {
        Self::option_by_type(option_type, session, pack)
            .and_then(|option| option.value_any().downcast_ref::<T>())
            .cloned()
            .unwrap_or(default)
    }

    pub fn values(&self) -> Vec<&dyn ResourcePackOption> {
        self.0.values().map(Arc::as_ref).collect()
    }

    /// The options of the session, and those of the pack that it doesn't override
    pub fn values_with_defaults<'a>(&'a self, pack: &'a OptionHolder) -> Vec<&'a dyn ResourcePackOption> {
        let defaults = pack.0.iter().filter(|(option_type, _)| !self.0.contains_key(option_type));
        self.0.iter().chain(defaults).map(|(_, option)| option.as_ref()).collect()
    }
}
