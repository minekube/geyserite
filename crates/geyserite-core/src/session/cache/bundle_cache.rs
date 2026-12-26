//! Bundle cache for managing bundle item contents
//!
//! Ported from: org/geysermc/geyser/session/cache/BundleCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/BundleCache.java
//!
//! Manages bundle items which are containers that can hold other items.
//! Bedrock requires special handling with dynamic container IDs.

use crate::inventory::GeyserItemStack;

/// Container ID used for bundles in Bedrock (BDS 1.21.44+)
pub const BUNDLE_CONTAINER_ID: i32 = 125;

/// Bundle data stored with a GeyserItemStack
///
/// Tracks the contents of a bundle and its Bedrock container ID.
#[derive(Debug, Clone)]
pub struct BundleData {
    /// Contents of the bundle (stack of items inside)
    contents: Vec<GeyserItemStack>,
    /// Bundle ID assigned for Bedrock protocol (-1 if not yet assigned)
    bundle_id: i32,
    /// Whether data is fresh from server (vs local modification)
    fresh_from_server: bool,
}

impl BundleData {
    /// Create empty bundle data
    pub fn new() -> Self {
        Self {
            contents: Vec::new(),
            bundle_id: -1,
            fresh_from_server: true,
        }
    }

    /// Create bundle data from item contents
    pub fn with_contents(contents: Vec<GeyserItemStack>) -> Self {
        Self {
            contents,
            bundle_id: -1,
            fresh_from_server: true,
        }
    }

    /// Get the bundle ID
    pub fn bundle_id(&self) -> i32 {
        self.bundle_id
    }

    /// Set the bundle ID
    pub fn set_bundle_id(&mut self, id: i32) {
        self.bundle_id = id;
    }

    /// Get the bundle contents
    pub fn contents(&self) -> &[GeyserItemStack] {
        &self.contents
    }

    /// Get mutable bundle contents
    pub fn contents_mut(&mut self) -> &mut Vec<GeyserItemStack> {
        &mut self.contents
    }

    /// Check if data is fresh from server
    pub fn is_fresh_from_server(&self) -> bool {
        self.fresh_from_server
    }

    /// Mark data as no longer fresh from server
    pub fn mark_modified(&mut self) {
        self.fresh_from_server = false;
    }

    /// Create a deep copy of this bundle data
    pub fn deep_copy(&self) -> Self {
        Self {
            contents: self.contents.iter().map(GeyserItemStack::copy).collect(),
            bundle_id: self.bundle_id,
            fresh_from_server: self.fresh_from_server,
        }
    }
}

impl Default for BundleData {
    fn default() -> Self {
        Self::new()
    }
}

/// Bundle cache for a session
///
/// Tracks bundle items and their Bedrock container IDs.
pub struct BundleCache {
    /// Next bundle ID to assign
    next_bundle_id: i32,
    /// Tick at which to release item (-1 = not waiting)
    release_tick: i64,
}

impl BundleCache {
    /// Create a new bundle cache
    pub fn new() -> Self {
        Self {
            next_bundle_id: 0,
            release_tick: -1,
        }
    }

    /// Gives a bundle the client doesn't know yet, and all of its contents, their IDs.
    ///
    /// Ported from: `BundleCache.markNewBundle`
    pub fn mark_new_bundle(
        &mut self,
        bundle_data: Option<&mut BundleData>,
        next_net_id: &mut dyn FnMut() -> i32,
    ) {
        let Some(data) = bundle_data else {
            return;
        };
        if data.bundle_id != -1 {
            return;
        }
        data.bundle_id = self.next_bundle_id;
        self.next_bundle_id += 1;
        for item in data.contents_mut() {
            item.set_net_id(next_net_id());
            self.mark_new_bundle(item.bundle_data_mut(), next_net_id);
        }
    }

    /// Await release of items (for bundle drop behavior)
    ///
    /// Called when player interacts with a bundle to start drop tracking.
    pub fn await_release(&mut self, current_tick: i64) {
        self.release_tick = current_tick + 1;
    }

    /// Mark that release has happened
    pub fn mark_release(&mut self) {
        self.release_tick = -1;
    }

    /// Tick the bundle cache
    ///
    /// Returns true if item should be released this tick.
    pub fn tick(&mut self, current_tick: i64) -> bool {
        if self.release_tick != -1 && current_tick >= self.release_tick {
            self.mark_release();
            return true;
        }
        false
    }

    /// Convert a raw slot index to Bedrock bundle slot
    ///
    /// Bundle slots are displayed in reverse order in Bedrock.
    pub fn platform_convert_slot(contents_size: usize, raw_slot: usize) -> usize {
        contents_size.saturating_sub(raw_slot + 1)
    }
}

impl Default for BundleCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bundle_data_creation() {
        let data = BundleData::new();
        assert_eq!(data.bundle_id(), -1);
        assert!(data.contents().is_empty());
        assert!(data.is_fresh_from_server());
    }

    #[test]
    fn test_bundle_data_with_contents() {
        let items = vec![
            GeyserItemStack::new(1, 32),
            GeyserItemStack::new(2, 64),
        ];
        let data = BundleData::with_contents(items);
        assert_eq!(data.contents().len(), 2);
    }

    #[test]
    fn test_bundle_cache_id_assignment() {
        let mut cache = BundleCache::new();
        let mut data = BundleData::new();
        let mut net_id = 1;

        cache.mark_new_bundle(Some(&mut data), &mut || {
            let id = net_id;
            net_id += 1;
            id
        });

        assert_eq!(data.bundle_id(), 0);

        // Second bundle gets ID 1
        let mut data2 = BundleData::new();
        cache.mark_new_bundle(Some(&mut data2), &mut || {
            let id = net_id;
            net_id += 1;
            id
        });

        assert_eq!(data2.bundle_id(), 1);
    }

    #[test]
    fn test_platform_convert_slot() {
        // With 3 items, slot 0 becomes slot 2, slot 1 becomes slot 1, slot 2 becomes slot 0
        assert_eq!(BundleCache::platform_convert_slot(3, 0), 2);
        assert_eq!(BundleCache::platform_convert_slot(3, 1), 1);
        assert_eq!(BundleCache::platform_convert_slot(3, 2), 0);
    }

    #[test]
    fn test_release_tick() {
        let mut cache = BundleCache::new();

        cache.await_release(100);
        assert!(!cache.tick(100)); // Not yet
        assert!(cache.tick(101));  // Now release
        assert!(!cache.tick(102)); // Already released
    }
}
