//! Implementation of GeyserDefineResourcePacksEvent
//!
//! Ported from: org/geysermc/geyser/event/type/GeyserDefineResourcePacksEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/type/GeyserDefineResourcePacksEventImpl.java

use crate::pack::{GeyserResourcePack, ResourcePackHolder};
use crate::util::{GeyserIntegratedPackUtil, INTEGRATED_PACK_UUID};
use geyserite_api::pack::option::{PriorityOption, ResourcePackOption};
use geyserite_api::pack::{
    ResourcePack, ResourcePackException, ResourcePackExceptionCause, ResourcePackOptionType,
};
use std::collections::HashMap;
use uuid::Uuid;

/// Implementation of GeyserDefineResourcePacksEvent
pub struct GeyserDefineResourcePacksEventImpl {
    packs: HashMap<Uuid, ResourcePackHolder>,
}

impl GeyserDefineResourcePacksEventImpl {
    /// Creates a new resource packs event implementation
    ///
    /// # Arguments
    /// * `pack_map` - Map of pack UUIDs to pack holders
    pub fn new(pack_map: HashMap<Uuid, ResourcePackHolder>) -> Self {
        let mut event = Self { packs: pack_map };
        event.register_geyser_pack();
        event
    }

    /// Returns the packs map
    pub fn packs(&self) -> &HashMap<Uuid, ResourcePackHolder> {
        &self.packs
    }

    /// Consumes the event and returns the packs map
    pub fn into_packs(self) -> HashMap<Uuid, ResourcePackHolder> {
        self.packs
    }

    /// Returns all registered resource packs
    pub fn resource_packs(&self) -> Vec<&dyn ResourcePack> {
        self.packs
            .values()
            .map(|holder| holder.pack() as &dyn ResourcePack)
            .collect()
    }

    /// Registers a resource pack with optional options
    ///
    /// # Arguments
    /// * `resource_pack` - The resource pack to register
    /// * `options` - Optional resource pack options
    ///
    /// # Errors
    /// Returns an error if the pack is not a GeyserResourcePack or if a duplicate UUID exists
    pub fn register(
        &mut self,
        resource_pack: &GeyserResourcePack,
        options: Option<&[&dyn ResourcePackOption]>,
    ) -> Result<(), ResourcePackException> {
        self.pre_process_pack(resource_pack)?;

        let uuid = resource_pack.uuid();
        if self.packs.contains_key(&uuid) {
            return Err(ResourcePackException::from_cause(
                ResourcePackExceptionCause::Duplicate,
            ));
        }

        let mut holder = ResourcePackHolder::of(resource_pack.clone());
        self.attempt_register_options(&mut holder, options)?;
        self.packs.insert(uuid, holder);
        Ok(())
    }

    /// Registers options for an existing resource pack
    ///
    /// # Arguments
    /// * `uuid` - The UUID of the pack
    /// * `options` - The options to register
    ///
    /// # Errors
    /// Returns an error if the pack is not found
    pub fn register_options(
        &mut self,
        uuid: Uuid,
        options: &[&dyn ResourcePackOption],
    ) -> Result<(), ResourcePackException> {
        let holder = self.packs.get_mut(&uuid).ok_or_else(|| {
            ResourcePackException::from_cause(ResourcePackExceptionCause::PackNotFound)
        })?;

        // The mutable option-holder update cannot coexist with a borrow into
        // the holder's pack. Resource packs are cheap `Arc`-backed clones.
        let pack = holder.pack().clone();
        // Validate options against the pack
        for option in options {
            option.validate(&pack)?;
        }
        holder
            .option_holder_mut()
            .validate_and_add(&pack, options)?;
        Ok(())
    }

    /// Returns all option types for a pack
    ///
    /// # Arguments
    /// * `uuid` - The UUID of the pack
    ///
    /// # Returns
    /// Collection of option types that are registered for this pack
    ///
    /// # Errors
    /// Returns an error if the pack is not found
    pub fn option_types(
        &self,
        uuid: Uuid,
    ) -> Result<Vec<ResourcePackOptionType>, ResourcePackException> {
        let pack_holder = self.packs.get(&uuid).ok_or_else(|| {
            ResourcePackException::from_cause(ResourcePackExceptionCause::PackNotFound)
        })?;

        // The OptionHolder stores only whether options are set, not the actual option values
        // Return the types of options that are registered
        Ok(pack_holder.option_holder().option_types())
    }

    /// Checks if a pack has a specific option type registered
    ///
    /// # Arguments
    /// * `uuid` - The UUID of the pack
    /// * `option_type` - The type of option to check for
    ///
    /// # Returns
    /// True if the option exists, false otherwise
    ///
    /// # Errors
    /// Returns an error if the pack is not found
    pub fn has_option(
        &self,
        uuid: Uuid,
        option_type: ResourcePackOptionType,
    ) -> Result<bool, ResourcePackException> {
        let pack_holder = self.packs.get(&uuid).ok_or_else(|| {
            ResourcePackException::from_cause(ResourcePackExceptionCause::PackNotFound)
        })?;

        Ok(pack_holder.option_holder().contains_key(option_type))
    }

    /// Unregisters a resource pack
    ///
    /// # Arguments
    /// * `uuid` - The UUID of the pack to unregister
    pub fn unregister(&mut self, uuid: Uuid) {
        self.packs.remove(&uuid);
    }

    /// Attempts to register options on a holder
    fn attempt_register_options(
        &self,
        holder: &mut ResourcePackHolder,
        options: Option<&[&dyn ResourcePackOption]>,
    ) -> Result<(), ResourcePackException> {
        if let Some(options) = options {
            let pack = holder.pack().clone();
            // Validate options against the pack
            for option in options {
                option.validate(&pack)?;
            }
            holder
                .option_holder_mut()
                .validate_and_add(&pack, options)?;
        }
        Ok(())
    }
}

impl GeyserIntegratedPackUtil for GeyserDefineResourcePacksEventImpl {
    fn put_integrated_pack(&mut self, pack: &GeyserResourcePack) -> Result<(), ResourcePackException> {
        self.packs.insert(INTEGRATED_PACK_UUID, ResourcePackHolder::of(pack.clone()));
        self.register_options(INTEGRATED_PACK_UUID, &[&PriorityOption::new(PriorityOption::LOW).expect("in range")])
    }

    fn unregister_integrated_pack(&mut self) {
        self.unregister(INTEGRATED_PACK_UUID);
    }

    fn integrated_pack_registered(&self) -> bool {
        self.packs.contains_key(&INTEGRATED_PACK_UUID)
    }
}
impl geyserite_api::event::Event for GeyserDefineResourcePacksEventImpl {}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a reload does, with the integrated pack still known from before.
    #[test]
    fn has_the_integrated_pack_every_time() {
        for _ in 0..2 {
            let mut event = GeyserDefineResourcePacksEventImpl::new(HashMap::new());
            assert!(event.integrated_pack_registered());
            assert!(event.has_option(INTEGRATED_PACK_UUID, ResourcePackOptionType::Priority).unwrap());

            let second = event.packs()[&INTEGRATED_PACK_UUID].pack().clone();
            assert!(event.register(&second, None).is_err(), "there can only be one");
            assert!(event.integrated_pack_registered());
        }
    }
}
