//! Registry entry context for reading registry data
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/RegistryEntryContext.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/RegistryEntryContext.java

use geyserite_api::util::Identifier;
use geyserite_protocol_java::packets::clientbound::RegistryEntry;
use std::borrow::Cow;
use std::collections::HashMap;

use crate::session::GeyserSession;
use crate::translator::text::MessageTranslator;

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
    /// The entry's data, or an empty compound when the wire sent `null` (see [`Self::data`]).
    /// Computed once at construction so [`Self::data`] can keep returning `&nbtx::Value`,
    /// matching Java's `RegistryEntryContext.data()` signature and letting readers (e.g.
    /// `Enchantment::read`) match on it more than once without moving it.
    data: Cow<'a, nbtx::Value>,
}

impl<'a> RegistryEntryContext<'a> {
    /// Create a new registry entry context
    pub fn new(
        entry: &'a RegistryEntry,
        key_id_map: &'a HashMap<Identifier, i32>,
        session: Option<&'a GeyserSession>,
    ) -> Self {
        let data = match entry.data.as_ref() {
            Some(value) => Cow::Borrowed(value),
            None => Cow::Owned(nbtx::Value::Compound(HashMap::new())),
        };
        Self {
            entry,
            key_id_map,
            session,
            data,
        }
    }

    /// Get the network ID for a registry key, or -1 if not found
    ///
    /// Note: This method requires the registry key to be looked up at read time.
    /// In the future, we may want to pre-populate data-driven registries with default values
    /// before decoding the registry packet, allowing registry readers to use JavaRegistryKey#key
    /// consistently without worrying about which lookup method to use.
    pub fn get_network_id(&self, registry_key: &Identifier) -> i32 {
        self.key_id_map.get(registry_key).copied().unwrap_or(-1)
    }

    /// Get the registry entry's ID
    pub fn id(&self) -> &str {
        &self.entry.id
    }

    /// Get the registry entry's data (NBT)
    ///
    /// On real Java, a `null` entry means "use the vanilla default for this key" - the server
    /// omits data when it matches the client's built-in registry.json, and
    /// `RegistryCache.readRegistry` substitutes a value read from
    /// `MinecraftProtocol.loadNetworkCodec()` before any reader ever sees the entry (see
    /// `RegistryCache.java`'s static initializer and `DEFAULTS` map). We haven't ported that
    /// vanilla-defaults codec, so unlike Java we can't recover the real value here. Rather than
    /// panic on a condition the wire protocol legitimately sends (matching how every other
    /// registry parser in `translator/protocol/java/registry_data.rs` already treats
    /// missing/absent fields - falling back to zero/empty defaults instead of crashing), fall
    /// back to an empty compound. This is a known accuracy gap versus Java for entries the
    /// server chooses not to resend, not a crash risk.
    pub fn data(&self) -> &nbtx::Value {
        &self.data
    }

    /// Deserialize a description component from the entry data
    ///
    /// Returns "MISSING GEYSER SESSION" if no session is available
    pub fn deserialize_description(&self) -> String {
        if let Some(session) = self.session {
            MessageTranslator::deserialize_description(session, self.data())
        } else {
            "MISSING GEYSER SESSION".to_string()
        }
    }

    /// Get the session, if available
    pub fn session(&self) -> Option<&GeyserSession> {
        self.session
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_data_returns_entry_data_when_present() {
        let entry = RegistryEntry {
            id: "minecraft:sharpness".to_string(),
            data: Some(nbtx::Value::Int(42)),
        };
        let key_id_map = HashMap::new();
        let context = RegistryEntryContext::new(&entry, &key_id_map, None);

        assert_eq!(context.data(), &nbtx::Value::Int(42));
    }

    #[test]
    fn test_data_falls_back_to_empty_compound_when_null() {
        // A `null` entry data is a real, legal condition on the wire (see the doc comment on
        // `data()`), not a protocol violation - this must not panic.
        let entry = RegistryEntry {
            id: "minecraft:sharpness".to_string(),
            data: None,
        };
        let key_id_map = HashMap::new();
        let context = RegistryEntryContext::new(&entry, &key_id_map, None);

        assert_eq!(context.data(), &nbtx::Value::Compound(HashMap::new()));
        // Calling it twice must keep working (this is exactly what `Enchantment::read` does -
        // matches multiple times against the same `data()` result).
        assert_eq!(context.data(), &nbtx::Value::Compound(HashMap::new()));
    }

    #[test]
    fn test_get_network_id_uses_key_id_map() {
        let entry = RegistryEntry {
            id: "minecraft:sharpness".to_string(),
            data: None,
        };
        let mut key_id_map = HashMap::new();
        let sharpness = Identifier::minecraft("sharpness").unwrap();
        key_id_map.insert(sharpness.clone(), 3);
        let context = RegistryEntryContext::new(&entry, &key_id_map, None);

        assert_eq!(context.get_network_id(&sharpness), 3);
        assert_eq!(
            context.get_network_id(&Identifier::minecraft("unknown").unwrap()),
            -1
        );
    }

    #[test]
    fn test_deserialize_description_without_session_returns_sentinel() {
        let entry = RegistryEntry {
            id: "minecraft:sharpness".to_string(),
            data: None,
        };
        let key_id_map = HashMap::new();
        let context = RegistryEntryContext::new(&entry, &key_id_map, None);

        assert_eq!(context.deserialize_description(), "MISSING GEYSER SESSION");
    }
}
