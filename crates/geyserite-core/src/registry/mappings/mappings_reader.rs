//! Generic custom mappings reader interface.
//!
//! Ported from: org/geysermc/geyser/registry/mappings/MappingsReader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/MappingsReader.java

use serde_json::{Map as JsonMap, Value as JsonValue};
use std::path::Path;

/// Reads one mapping section from a custom mappings file.
pub trait MappingsReader<K, V>: Send + Sync {
    /// Reads the already-selected mapping object and emits each parsed mapping.
    fn read(&self, file: &Path, mappings: &JsonMap<String, JsonValue>, consumer: &mut dyn FnMut(K, V));
}
