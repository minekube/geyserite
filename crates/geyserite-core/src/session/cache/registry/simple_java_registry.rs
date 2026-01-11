//! Simple Java registry implementation
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/SimpleJavaRegistry.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/SimpleJavaRegistry.java

use super::{JavaRegistry, RegistryEntryData};

/// Simple implementation of JavaRegistry backed by a Vec
pub struct SimpleJavaRegistry<T> {
    entries: Vec<RegistryEntryData<T>>,
}

impl<T> SimpleJavaRegistry<T> {
    /// Create a new empty registry
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Reset the registry with new entries
    pub fn reset(&mut self, entries: Vec<RegistryEntryData<T>>) {
        self.entries = entries;
        // Trim capacity to match length (like Java's ObjectArrayList.trim())
        self.entries.shrink_to_fit();
    }
}

impl<T> Default for SimpleJavaRegistry<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> JavaRegistry<T> for SimpleJavaRegistry<T>
where
    T: Clone + Send + Sync,
{
    fn entries(&self) -> &[RegistryEntryData<T>] {
        &self.entries
    }
}

impl<T> std::fmt::Debug for SimpleJavaRegistry<T>
where
    T: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SimpleJavaRegistry")
            .field("entries", &self.entries)
            .finish()
    }
}
