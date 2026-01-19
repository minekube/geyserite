//! Event called when Geyser initializes a session and is in the process of sending resource packs
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionLoadResourcePacksEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionLoadResourcePacksEvent.java

use crate::connection::GeyserConnection;
use crate::pack::exception::ResourcePackException;
use crate::pack::option::ResourcePackOption;
use crate::pack::ResourcePack;
use crate::Event;
use std::collections::HashMap;
use uuid::Uuid;

/// Called when Geyser initializes a session for a new Bedrock client and is in the process of sending resource packs.
///
/// This trait provides methods to manage resource packs for a session, including registering new packs,
/// setting pack options, and controlling client features like vibrant visuals.
///
/// Ported from: org/geysermc/geyser/api/event/bedrock/SessionLoadResourcePacksEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionLoadResourcePacksEvent.java
pub trait SessionLoadResourcePacksEvent: Event {
    /// Gets the connection for this event
    fn connection(&self) -> &dyn GeyserConnection;

    /// Gets the resource packs that will be sent to this connection.
    /// To remove packs, use `unregister`, as the list returned by this method is unmodifiable.
    ///
    /// # Returns
    /// An unmodifiable list of resource packs
    fn resource_packs(&self) -> Vec<&dyn ResourcePack>;

    /// Registers a resource pack to be sent to the client.
    /// This is a legacy method, use `register_with_options` instead.
    ///
    /// # Parameters
    /// - `pack`: The resource pack that will be sent to the client
    ///
    /// # Returns
    /// true if registration was successful
    ///
    /// # Deprecated
    /// Use `register_with_options` instead
    #[deprecated(note = "Use register_with_options instead")]
    fn register(&mut self, pack: Box<dyn ResourcePack>) -> bool;

    /// Registers a resource pack to be sent to the client, optionally alongside
    /// specific options specifying how it will be applied by the client.
    ///
    /// # Parameters
    /// - `pack`: The resource pack that will be sent to the client
    /// - `options`: Options that specify how the client loads the pack
    ///
    /// # Errors
    /// Returns an error if an issue occurred during pack registration
    fn register_with_options(
        &mut self,
        pack: Box<dyn ResourcePack>,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException>;

    /// Sets options for a resource pack.
    /// This method can also be used to override options for resource packs already registered
    /// in the GeyserDefineResourcePacksEvent.
    ///
    /// # Parameters
    /// - `uuid`: The uuid of the resource pack to register the options for
    /// - `options`: The options to register for the resource pack
    ///
    /// # Errors
    /// Returns an error if an issue occurred during option registration
    fn register_options(
        &mut self,
        uuid: Uuid,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException>;

    /// Returns a collection of options for a registered resource pack.
    /// The collection returned here is not modifiable.
    ///
    /// # Parameters
    /// - `uuid`: The resource pack for which the options are set
    ///
    /// # Returns
    /// A collection of resource pack options
    ///
    /// # Errors
    /// Returns an error if the pack was not registered
    fn options(&self, uuid: Uuid) -> Result<Vec<&dyn ResourcePackOption>, ResourcePackException>;

    /// Returns the current option, or None, for a given option type.
    ///
    /// # Parameters
    /// - `uuid`: The resource pack for which to query this option type
    /// - `option_type`: The type of the option to query
    ///
    /// # Returns
    /// The option if present, or None
    ///
    /// # Errors
    /// Returns an error if the queried option is invalid or not present on the resource pack
    fn option(
        &self,
        uuid: Uuid,
        option_type: crate::pack::option::ResourcePackOptionType,
    ) -> Result<Option<&dyn ResourcePackOption>, ResourcePackException>;

    /// Unregisters a resource pack from the list of packs sent to this connection.
    ///
    /// # Parameters
    /// - `uuid`: The UUID of the resource pack to be removed
    ///
    /// # Returns
    /// true if the pack was successfully unregistered
    fn unregister(&mut self, uuid: Uuid) -> bool;

    /// Whether to forcefully disable vibrant visuals for joining clients.
    /// While vibrant visuals are nice to look at, they can cause issues with
    /// some resource packs.
    ///
    /// # Parameters
    /// - `enabled`: Whether vibrant visuals are allowed. This is true by default.
    fn allow_vibrant_visuals(&mut self, enabled: bool);
}

/// Concrete implementation of SessionLoadResourcePacksEvent
///
/// This provides a default implementation that can be used when firing the event.
pub struct SessionLoadResourcePacksEventImpl {
    connection: Box<dyn GeyserConnection>,
    packs: HashMap<Uuid, Box<dyn ResourcePack>>,
    pack_options: HashMap<Uuid, Vec<Box<dyn ResourcePackOption>>>,
    vibrant_visuals_allowed: bool,
}

impl SessionLoadResourcePacksEventImpl {
    /// Create a new session load resource packs event
    ///
    /// # Parameters
    /// - `connection`: The connection for this event
    pub fn new(connection: Box<dyn GeyserConnection>) -> Self {
        Self {
            connection,
            packs: HashMap::new(),
            pack_options: HashMap::new(),
            vibrant_visuals_allowed: true,
        }
    }

    /// Get whether vibrant visuals are allowed
    pub fn is_vibrant_visuals_allowed(&self) -> bool {
        self.vibrant_visuals_allowed
    }
}

impl Event for SessionLoadResourcePacksEventImpl {}

impl SessionLoadResourcePacksEvent for SessionLoadResourcePacksEventImpl {
    fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }

    fn resource_packs(&self) -> Vec<&dyn ResourcePack> {
        self.packs.values().map(|p| &**p as &dyn ResourcePack).collect()
    }

    fn register(&mut self, pack: Box<dyn ResourcePack>) -> bool {
        let uuid = pack.uuid();
        if self.packs.contains_key(&uuid) {
            return false;
        }
        self.packs.insert(uuid, pack);
        true
    }

    fn register_with_options(
        &mut self,
        pack: Box<dyn ResourcePack>,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException> {
        let uuid = pack.uuid();
        if self.packs.contains_key(&uuid) {
            return Err(ResourcePackException::from_cause(
                crate::pack::exception::Cause::Duplicate,
            ));
        }
        self.packs.insert(uuid, pack);
        if !options.is_empty() {
            self.pack_options.insert(uuid, options);
        }
        Ok(())
    }

    fn register_options(
        &mut self,
        uuid: Uuid,
        options: Vec<Box<dyn ResourcePackOption>>,
    ) -> Result<(), ResourcePackException> {
        if !self.packs.contains_key(&uuid) {
            return Err(ResourcePackException::from_cause(
                crate::pack::exception::Cause::PackNotFound,
            ));
        }
        self.pack_options.insert(uuid, options);
        Ok(())
    }

    fn options(&self, uuid: Uuid) -> Result<Vec<&dyn ResourcePackOption>, ResourcePackException> {
        if !self.packs.contains_key(&uuid) {
            return Err(ResourcePackException::from_cause(
                crate::pack::exception::Cause::PackNotFound,
            ));
        }
        Ok(self
            .pack_options
            .get(&uuid)
            .map(|opts| opts.iter().map(|o| &**o as &dyn ResourcePackOption).collect())
            .unwrap_or_default())
    }

    fn option(
        &self,
        uuid: Uuid,
        option_type: crate::pack::option::ResourcePackOptionType,
    ) -> Result<Option<&dyn ResourcePackOption>, ResourcePackException> {
        if !self.packs.contains_key(&uuid) {
            return Err(ResourcePackException::from_cause(
                crate::pack::exception::Cause::PackNotFound,
            ));
        }

        if let Some(options) = self.pack_options.get(&uuid) {
            for opt in options {
                if opt.option_type() == option_type {
                    return Ok(Some(&**opt as &dyn ResourcePackOption));
                }
            }
        }
        Ok(None)
    }

    fn unregister(&mut self, uuid: Uuid) -> bool {
        self.pack_options.remove(&uuid);
        self.packs.remove(&uuid).is_some()
    }

    fn allow_vibrant_visuals(&mut self, enabled: bool) {
        self.vibrant_visuals_allowed = enabled;
    }
}
