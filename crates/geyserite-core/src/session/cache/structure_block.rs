//! Structure block cache for tracking structure block state
//!
//! Ported from: org/geysermc/geyser/session/cache/StructureBlockCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/StructureBlockCache.java

use crate::origin::Shift;

/// Cache for structure block state
///
/// Used to track the current structure being edited and any offset
/// adjustments needed for parity between Java and Bedrock.
#[derive(Debug, Default)]
pub struct StructureBlockCache {
    /// Stores the current structure's name to detect changes in the loaded structure
    current_structure_name: Option<String>,

    /// Stores the offset changes added by Geyser that ensure structure bounds
    /// are the same for Java and Bedrock
    bedrock_offset: Option<(i32, i32, i32)>,

    /// Stores the current structure block position while we're waiting on the Java
    /// server to send the data we need
    current_structure_block: Option<(i32, i32, i32)>,
}

impl StructureBlockCache {
    /// Create a new structure block cache
    pub fn new() -> Self {
        Self::default()
    }

    /// Get the current structure name
    pub fn current_structure_name(&self) -> Option<&str> {
        self.current_structure_name.as_deref()
    }

    /// Set the current structure name
    pub fn set_current_structure_name(&mut self, name: Option<String>) {
        self.current_structure_name = name;
    }

    /// Get the bedrock offset adjustment
    pub fn bedrock_offset(&self) -> Option<(i32, i32, i32)> {
        self.bedrock_offset
    }

    /// Set the bedrock offset adjustment
    pub fn set_bedrock_offset(&mut self, offset: Option<(i32, i32, i32)>) {
        self.bedrock_offset = offset;
    }

    /// Get the current structure block position
    pub fn current_structure_block(&self) -> Option<(i32, i32, i32)> {
        self.current_structure_block
    }

    /// Set the current structure block position
    pub fn set_current_structure_block(&mut self, pos: Option<(i32, i32, i32)>) {
        self.current_structure_block = pos;
    }

    /// `bedrock_offset` is relative
    pub(crate) fn shift(&mut self, by: Shift) {
        self.current_structure_block = self.current_structure_block.map(|position| by.block(position));
    }

    /// Clear all cached data
    pub fn clear(&mut self) {
        self.current_structure_name = None;
        self.current_structure_block = None;
        self.bedrock_offset = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_structure_block_cache() {
        let mut cache = StructureBlockCache::new();

        assert!(cache.current_structure_name().is_none());
        assert!(cache.bedrock_offset().is_none());
        assert!(cache.current_structure_block().is_none());

        cache.set_current_structure_name(Some("test_structure".to_string()));
        cache.set_bedrock_offset(Some((1, 2, 3)));
        cache.set_current_structure_block(Some((10, 64, 20)));

        assert_eq!(cache.current_structure_name(), Some("test_structure"));
        assert_eq!(cache.bedrock_offset(), Some((1, 2, 3)));
        assert_eq!(cache.current_structure_block(), Some((10, 64, 20)));

        cache.clear();

        assert!(cache.current_structure_name().is_none());
        assert!(cache.bedrock_offset().is_none());
        assert!(cache.current_structure_block().is_none());
    }
}
