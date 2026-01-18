//! Registry entry context for reading registry data
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/RegistryEntryContext.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/RegistryEntryContext.java

use geyserite_api::util::Identifier;
use geyserite_protocol_java::packets::clientbound::RegistryEntry;
use std::collections::HashMap;

use crate::session::GeyserSession;

/// Used to store context around a single registry entry when reading said entry's NBT.
///
/// Contains the registry entry being read, a map of resource locations to network IDs,
/// and optionally a GeyserSession for accessing translation capabilities.
pub struct RegistryEntryContext<'a> {
    /// The registry entry being read
    entry: &'a RegistryEntry,
    /// A map for each of the resource location's in the registry and their respective network IDs
    key_id_map: &'a HashMap<Identifier, i32>,
    /// The Geyser session. Empty during testing.
    session: Option<&'a GeyserSession>,
}

impl<'a> RegistryEntryContext<'a> {
    /// Create a new registry entry context
    pub fn new(
        entry: &'a RegistryEntry,
        key_id_map: &'a HashMap<Identifier, i32>,
        session: Option<&'a GeyserSession>,
    ) -> Self {
        Self {
            entry,
            key_id_map,
            session,
        }
    }

    /// Get the network ID for a registry key, or -1 if not found
    ///
    /// TODO: not a fan of this. With JavaRegistryKey#key now being a thing, I'd rather have that always used,
    /// so that registry readers won't have to worry about using the right method. This would require
    /// pre-populating all data-driven registries with default (probably null) values before actually
    /// decoding the data from the registry packet. This could also be helpful in the future when a
    /// data-driven registry reader needs to use an element from another data-driven registry
    pub fn get_network_id(&self, registry_key: &Identifier) -> i32 {
        self.key_id_map.get(registry_key).copied().unwrap_or(-1)
    }

    /// Get the registry entry's ID
    pub fn id(&self) -> &str {
        &self.entry.id
    }

    /// Get the registry entry's data (NBT)
    ///
    /// Not annotated as nullable because data should never be null here
    pub fn data(&self) -> &nbtx::Value {
        self.entry.data.as_ref().expect("Registry entry data should not be null")
    }

    /// Deserialize a description component from the entry data
    ///
    /// Returns "MISSING GEYSER SESSION" if no session is available
    pub fn deserialize_description(&self) -> String {
        if let Some(_session) = self.session {
            // TODO: Use MessageTranslator::deserialize_description when available
            // For now, return a placeholder
            format!("TODO: deserialize description for {}", self.id())
        } else {
            "MISSING GEYSER SESSION".to_string()
        }
    }

    /// Get the session, if available
    pub fn session(&self) -> Option<&GeyserSession> {
        self.session
    }
}
