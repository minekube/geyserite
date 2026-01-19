//! Implementation of GeyserDefineResourcePacksEvent
//!
//! Ported from: org/geysermc/geyser/event/type/GeyserDefineResourcePacksEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/type/GeyserDefineResourcePacksEventImpl.java

use crate::pack::{GeyserResourcePack, ResourcePackHolder};
use crate::util::{GeyserIntegratedPackUtil, INTEGRATED_PACK_UUID};
use geyserite_api::pack::{ResourcePack, ResourcePackException, ResourcePackExceptionCause, ResourcePackOptionType};
use geyserite_api::pack::option::ResourcePackOption;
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
        <Self as GeyserIntegratedPackUtil>::register_geyser_pack(&mut event);
        event
    }

    /// Returns the packs map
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
        <Self as GeyserIntegratedPackUtil>::pre_process_pack(resource_pack)?;

        let uuid = resource_pack.uuid();
        if self.packs.contains_key(&uuid) {
            return Err(ResourcePackException::from_cause(ResourcePackExceptionCause::Duplicate));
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
        let holder = self
            .packs
            .get_mut(&uuid)
            .ok_or_else(|| ResourcePackException::from_cause(ResourcePackExceptionCause::PackNotFound))?;

        // Get pack reference first to avoid borrow conflict
        let pack: &dyn ResourcePack = holder.pack();
        // Validate options against the pack
        for option in options {
            option.validate(pack)?;
        }
        // Then add them
        for option in options {
            holder.option_holder_mut().put(option.option_type(), ());
        }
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
    pub fn option_types(&self, uuid: Uuid) -> Result<Vec<ResourcePackOptionType>, ResourcePackException> {
        let pack_holder = self
            .packs
            .get(&uuid)
            .ok_or_else(|| ResourcePackException::from_cause(ResourcePackExceptionCause::PackNotFound))?;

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
        let pack_holder = self
            .packs
            .get(&uuid)
            .ok_or_else(|| ResourcePackException::from_cause(ResourcePackExceptionCause::PackNotFound))?;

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
            // Get pack reference first to avoid borrow conflict
            let pack: &dyn ResourcePack = holder.pack();
            // Validate options against the pack
            for option in options {
                option.validate(pack)?;
            }
            // Then add them
            for option in options {
                holder.option_holder_mut().put(option.option_type(), ());
            }
        }
        Ok(())
    }
}

impl GeyserIntegratedPackUtil for GeyserDefineResourcePacksEventImpl {
    fn unregister_integrated_pack(&mut self) {
        self.unregister(INTEGRATED_PACK_UUID);
    }

    fn integrated_pack_registered(&self) -> bool {
        self.packs
            .contains_key(&INTEGRATED_PACK_UUID)
    }
}
impl geyserite_api::event::Event for GeyserDefineResourcePacksEventImpl {}
