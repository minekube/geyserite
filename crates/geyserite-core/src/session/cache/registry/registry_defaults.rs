//! The registry entries that Java has built in, which servers don't send to clients that know them
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/RegistryCache.java (`DEFAULTS`)

use std::collections::HashMap;

use flate2::read::GzDecoder;
use nbtx::Value;
use once_cell::sync::Lazy;

use crate::util::nbt_map::NbtMapExt;

/// Of MCProtocolLib for Java 26.4.1
static NETWORK_CODEC: &[u8] = include_bytes!("../../../../resources/networkCodec.nbt");

/// The entries of each registry by their keys
static DEFAULTS: Lazy<HashMap<String, HashMap<String, Value>>> = Lazy::new(|| {
    let mut codec = GzDecoder::new(NETWORK_CODEC);
    let codec = nbtx::from_be_bytes(&mut codec).expect("the network codec is valid");
    let Value::Compound(registries) = codec else { unreachable!("the network codec is a compound") };
    let entries = |registry: &Value| match registry {
        Value::Compound(registry) => registry
            .compounds("value")
            .filter_map(|entry| Some((entry.string("name").to_string(), entry.get("element")?.clone())))
            .collect(),
        _ => HashMap::new(),
    };
    registries.iter().map(|(key, registry)| (key.clone(), entries(registry))).collect()
});

pub fn get(registry: &str, key: &str) -> Option<&'static Value> {
    DEFAULTS.get(registry)?.get(key)
}

/// The keys of all entries, in no order
#[cfg(test)]
pub fn keys(registry: &str) -> impl Iterator<Item = &str> {
    DEFAULTS[registry].keys().map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::java::JavaRegistries;

    #[test]
    fn every_registry_has_defaults() {
        for registry in JavaRegistries::NETWORKED {
            assert!(!DEFAULTS[*registry].is_empty(), "{registry}");
        }
        let Some(Value::Compound(chat)) = get(JavaRegistries::CHAT_TYPE.name, "minecraft:chat") else {
            panic!("no chat type");
        };
        assert_eq!(chat.compound("chat").unwrap().string("translation_key"), "chat.type.text");
        assert_eq!(get(JavaRegistries::CHAT_TYPE.name, "minecraft:unknown"), None);
    }
}
