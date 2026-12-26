//! The registry entries that Java has built in, which servers don't send to clients that know them
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/RegistryCache.java (`DEFAULTS`)

use std::collections::HashMap;

use flate2::read::GzDecoder;
use nbtx::Value;

use crate::util::nbt_map::NbtMapExt;

/// Of MCProtocolLib for Java 26.4.1
static NETWORK_CODEC: &[u8] = include_bytes!("../../../../resources/networkCodec.nbt");

/// The entries of each registry by their keys. They are only needed when a server is seen for the first
/// time, and have more than a megabyte.
pub struct RegistryDefaults(HashMap<String, HashMap<String, Value>>);

impl RegistryDefaults {
    pub fn read() -> Self {
        let mut codec = GzDecoder::new(NETWORK_CODEC);
        let codec = nbtx::from_be_bytes(&mut codec).expect("the network codec is valid");
        let Value::Compound(registries) = codec else { unreachable!("the network codec is a compound") };
        let entry = |mut entry: Value| {
            let Value::Compound(entry) = &mut entry else { return None };
            Some((entry.string("name").to_string(), entry.remove("element")?))
        };
        let entries = |mut registry: Value| match &mut registry {
            Value::Compound(registry) => match registry.remove("value") {
                Some(Value::List(entries)) => entries.into_iter().filter_map(entry).collect(),
                _ => HashMap::new(),
            },
            _ => HashMap::new(),
        };
        Self(registries.into_iter().map(|(key, registry)| (key, entries(registry))).collect())
    }

    pub fn get(&self, registry: &str, key: &str) -> Option<&Value> {
        self.0.get(registry)?.get(key)
    }

    /// The keys of all entries, in no order
    #[cfg(test)]
    pub fn keys(&self, registry: &str) -> impl Iterator<Item = &str> {
        self.0[registry].keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::java::JavaRegistries;

    #[test]
    fn every_registry_has_defaults() {
        let defaults = RegistryDefaults::read();
        for registry in JavaRegistries::NETWORKED {
            assert!(!defaults.0[*registry].is_empty(), "{registry}");
        }
        let Some(Value::Compound(chat)) = defaults.get(JavaRegistries::CHAT_TYPE.name, "minecraft:chat") else {
            panic!("no chat type");
        };
        assert_eq!(chat.compound("chat").unwrap().string("translation_key"), "chat.type.text");
        assert_eq!(defaults.get(JavaRegistries::CHAT_TYPE.name, "minecraft:unknown"), None);
    }
}
