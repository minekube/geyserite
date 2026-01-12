//! Geyser define resource packs event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineResourcePacksEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineResourcePacksEvent.java

use crate::pack::{ResourcePack, ResourcePackOption};
use crate::pack::exception::ResourcePackException;
use uuid::Uuid;

/// Called when ResourcePacks are loaded within Geyser
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineResourcePacksEvent.java
pub trait GeyserDefineResourcePacksEvent {
    /// Gets the ResourcePacks that will be sent to connecting Bedrock clients.
    /// To remove packs, use unregister(), as the list returned by this method is unmodifiable.
    fn resource_packs(&self) -> Vec<&dyn ResourcePack>;

    /// Registers a ResourcePack to be sent to the client, optionally alongside
    /// ResourcePackOptions specifying how it will be applied on clients.
    ///
    /// # Arguments
    /// * `pack` - A resource pack that will be sent to the client
    /// * `options` - ResourcePackOptions that specify how clients load the pack
    ///
    /// # Errors
    /// Returns ResourcePackException if an issue occurred during pack registration
    fn register(
        &mut self,
        pack: &dyn ResourcePack,
        options: &[&dyn ResourcePackOption],
    ) -> Result<(), ResourcePackException>;

    /// Sets ResourcePackOptions for a ResourcePack.
    ///
    /// # Arguments
    /// * `uuid` - The UUID of the resource pack to register the options for
    /// * `options` - The ResourcePackOptions to register for the resource pack
    ///
    /// # Errors
    /// Returns ResourcePackException if an issue occurred during ResourcePackOption registration
    fn register_options(
        &mut self,
        uuid: Uuid,
        options: &[&dyn ResourcePackOption],
    ) -> Result<(), ResourcePackException>;

    /// Returns a collection of ResourcePackOptions for a registered ResourcePack.
    /// The collection returned here is not modifiable.
    ///
    /// # Arguments
    /// * `uuid` - The UUID of the ResourcePack for which the options are set
    ///
    /// # Errors
    /// Returns ResourcePackException if the pack was not registered
    fn options(&self, uuid: Uuid) -> Result<Vec<&dyn ResourcePackOption>, ResourcePackException>;

    /// Returns the current option, or None, for a given ResourcePackOption::Type.
    ///
    /// # Arguments
    /// * `uuid` - The ResourcePack for which to query this option type
    /// * `option_type` - The type of the option to query
    ///
    /// # Errors
    /// Returns ResourcePackException if the queried option is invalid or not present on the resource pack
    fn option(
        &self,
        uuid: Uuid,
        option_type: &str,
    ) -> Result<Option<&dyn ResourcePackOption>, ResourcePackException>;

    /// Unregisters a ResourcePack from the list of packs sent to connecting Bedrock clients.
    ///
    /// # Arguments
    /// * `uuid` - The UUID of the ResourcePack to be removed
    fn unregister(&mut self, uuid: Uuid);
}
