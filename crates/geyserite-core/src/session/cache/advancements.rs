//! Advancements cache
//!
//! Ported from: org/geysermc/geyser/session/cache/AdvancementsCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/AdvancementsCache.java
//!
//! Stores the player's advancements and progress.

use std::collections::HashMap;

use parking_lot::RwLock;

/// Display data for an advancement
#[derive(Debug, Clone)]
pub struct AdvancementDisplayData {
    /// Title of the advancement
    pub title: String,
    /// Description of the advancement
    pub description: String,
    /// Whether this advancement is hidden until earned
    pub hidden: bool,
    /// The frame type (task, goal, challenge)
    pub advancement_type: AdvancementType,
}

/// The type/frame of an advancement
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvancementType {
    /// Normal task
    Task,
    /// Goal (harder task)
    Goal,
    /// Challenge (hardest)
    Challenge,
}

/// Represents a Minecraft advancement
#[derive(Debug, Clone)]
pub struct GeyserAdvancement {
    /// The advancement ID
    pub id: String,
    /// Parent advancement ID (None for root advancements)
    pub parent_id: Option<String>,
    /// Display data for the advancement
    pub display_data: AdvancementDisplayData,
    /// Requirements for completing this advancement
    /// Outer list is AND, inner list is OR
    pub requirements: Vec<Vec<String>>,
}

impl GeyserAdvancement {
    /// Get the root advancement ID for this advancement
    pub fn get_root_id(&self, cache: &AdvancementsCache) -> Option<String> {
        let mut current_id = self.id.clone();
        let mut parent = self.parent_id.clone();

        while let Some(pid) = parent {
            current_id = pid.clone();
            let advancements = cache.stored_advancements.read();
            if let Some(advancement) = advancements.get(&pid) {
                parent = advancement.parent_id.clone();
            } else {
                break;
            }
        }

        Some(current_id)
    }

    /// Get the display color based on advancement type
    pub fn get_display_color(&self) -> &str {
        match self.display_data.advancement_type {
            AdvancementType::Challenge => "§5", // Dark purple
            AdvancementType::Task | AdvancementType::Goal => "§a", // Green
        }
    }
}

/// Cache for storing player advancements
pub struct AdvancementsCache {
    /// Stores the player's advancement progress
    /// Map of advancement ID -> (criterion ID -> timestamp)
    pub stored_advancement_progress: RwLock<HashMap<String, HashMap<String, i64>>>,
    /// Stores advancements for the player
    pub stored_advancements: RwLock<HashMap<String, GeyserAdvancement>>,
    /// Currently selected advancement category (tab) ID
    current_advancement_category_id: RwLock<Option<String>>,
    /// Whether a form is currently open
    form_open: RwLock<bool>,
}

impl AdvancementsCache {
    /// Create a new advancements cache
    pub fn new() -> Self {
        Self {
            stored_advancement_progress: RwLock::new(HashMap::new()),
            stored_advancements: RwLock::new(HashMap::new()),
            current_advancement_category_id: RwLock::new(None),
            form_open: RwLock::new(false),
        }
    }

    /// Set the current advancement category ID (tab)
    ///
    /// Based on Java's AdvancementsCache.setCurrentAdvancementCategoryId().
    /// When the category changes, the form needs to be rebuilt if open.
    ///
    /// # Note
    /// Form rebuild logic is handled by the caller (GeyserSession) since the
    /// cache doesn't have a session reference. Callers should use this pattern:
    /// ```ignore
    /// let old_category = session.advancements_cache().current_advancement_category_id();
    /// session.advancements_cache().set_current_advancement_category_id(new_category);
    /// if session.advancements_cache().is_form_open() && old_category != new_category {
    ///     session.close_form();
    ///     session.advancements_cache().build_and_show_menu(session);
    /// }
    /// ```
    pub fn set_current_advancement_category_id(&self, category_id: Option<String>) {
        let mut current = self.current_advancement_category_id.write();
        if *current != category_id {
            *current = category_id;
        }
    }

    /// Get the current advancement category ID
    pub fn current_advancement_category_id(&self) -> Option<String> {
        self.current_advancement_category_id.read().clone()
    }

    /// Check if the form is open
    pub fn is_form_open(&self) -> bool {
        *self.form_open.read()
    }

    /// Set whether the form is open
    pub fn set_form_open(&self, open: bool) {
        *self.form_open.write() = open;
    }

    /// Add or update an advancement
    pub fn add_advancement(&self, advancement: GeyserAdvancement) {
        let mut advancements = self.stored_advancements.write();
        advancements.insert(advancement.id.clone(), advancement);
    }

    /// Remove an advancement
    pub fn remove_advancement(&self, id: &str) {
        let mut advancements = self.stored_advancements.write();
        advancements.remove(id);
    }

    /// Update progress for an advancement
    pub fn update_progress(&self, advancement_id: &str, progress: HashMap<String, i64>) {
        let mut stored_progress = self.stored_advancement_progress.write();
        stored_progress.insert(advancement_id.to_string(), progress);
    }

    /// Get progress for an advancement
    pub fn get_progress(&self, advancement: &GeyserAdvancement) -> i32 {
        if advancement.requirements.is_empty() {
            return 0;
        }

        let mut progress = 0;
        let stored_progress = self.stored_advancement_progress.read();

        if let Some(progress_map) = stored_progress.get(&advancement.id) {
            // Each advancement's requirement must be fulfilled
            for requirements in &advancement.requirements {
                for requirement in requirements {
                    if let Some(&obtained) = progress_map.get(requirement) {
                        // -1 means not yet fulfilled
                        if obtained != -1 {
                            progress += 1;
                        }
                    }
                }
            }
        }

        progress
    }

    /// Check if an advancement is earned
    pub fn is_earned(&self, advancement: &GeyserAdvancement) -> bool {
        if advancement.requirements.is_empty() {
            return false;
        }
        self.get_progress(advancement) >= advancement.requirements.len() as i32
    }

    /// Clear all advancements and progress
    pub fn clear(&self) {
        self.stored_advancements.write().clear();
        self.stored_advancement_progress.write().clear();
        *self.current_advancement_category_id.write() = None;
        *self.form_open.write() = false;
    }

    /// Build form buttons for the advancements menu
    ///
    /// Returns a list of buttons for the main advancement categories (tabs).
    pub fn build_form(&self) -> Vec<super::super::FormButton> {
        let advancements = self.stored_advancements.read();

        // Find root advancements (those without parents). A hidden advancement is only listed
        // once earned - unearned hidden entries stay invisible even though they're now stored
        // (see `JavaUpdateAdvancementsTranslator`'s ingest, which no longer filters them out).
        // Ported from GeyserMC/Geyser@1e448d692 ("Fix: Keep completed hidden advancements in the
        // advancements list", #6616).
        let mut root_advancements: Vec<_> = advancements
            .values()
            .filter(|adv| {
                adv.parent_id.is_none() && (self.is_earned(adv) || !adv.display_data.hidden)
            })
            .collect();

        // Sort by ID for consistent ordering
        root_advancements.sort_by(|a, b| a.id.cmp(&b.id));

        root_advancements
            .iter()
            .map(|adv| {
                let earned_count = self.count_earned_in_tree(&adv.id);
                let total_count = self.count_total_in_tree(&adv.id);
                super::super::FormButton::new(format!(
                    "{} ({}/{})",
                    adv.display_data.title, earned_count, total_count
                ))
            })
            .collect()
    }

    /// Count earned advancements in an advancement tree
    fn count_earned_in_tree(&self, root_id: &str) -> i32 {
        let advancements = self.stored_advancements.read();
        let mut count = 0;

        for adv in advancements.values() {
            // Check if this advancement is in the tree rooted at root_id
            if adv.id == root_id || self.is_in_tree(&adv.id, root_id, &advancements) {
                if self.is_earned(adv) {
                    count += 1;
                }
            }
        }

        count
    }

    /// Count total advancements in an advancement tree
    fn count_total_in_tree(&self, root_id: &str) -> i32 {
        let advancements = self.stored_advancements.read();
        let mut count = 0;

        for adv in advancements.values() {
            // Check if this advancement is in the tree rooted at root_id
            if adv.id == root_id || self.is_in_tree(&adv.id, root_id, &advancements) {
                count += 1;
            }
        }

        count
    }

    /// Check if an advancement is in the tree rooted at root_id
    fn is_in_tree(
        &self,
        advancement_id: &str,
        root_id: &str,
        advancements: &HashMap<String, GeyserAdvancement>,
    ) -> bool {
        let mut current_id = advancement_id.to_string();

        loop {
            if current_id == root_id {
                return true;
            }

            if let Some(adv) = advancements.get(&current_id) {
                if let Some(ref parent) = adv.parent_id {
                    current_id = parent.clone();
                } else {
                    return false;
                }
            } else {
                return false;
            }
        }
    }
}

impl Default for AdvancementsCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_creation() {
        let cache = AdvancementsCache::new();
        assert!(cache.stored_advancements.read().is_empty());
        assert!(cache.current_advancement_category_id().is_none());
    }

    #[test]
    fn test_add_advancement() {
        let cache = AdvancementsCache::new();

        let advancement = GeyserAdvancement {
            id: "minecraft:story/root".to_string(),
            parent_id: None,
            display_data: AdvancementDisplayData {
                title: "Minecraft".to_string(),
                description: "The heart and story of the game".to_string(),
                hidden: false,
                advancement_type: AdvancementType::Task,
            },
            requirements: vec![],
        };

        cache.add_advancement(advancement);
        assert!(cache.stored_advancements.read().contains_key("minecraft:story/root"));
    }

    fn root_advancement(id: &str, hidden: bool, requirements: Vec<Vec<String>>) -> GeyserAdvancement {
        GeyserAdvancement {
            id: id.to_string(),
            parent_id: None,
            display_data: AdvancementDisplayData {
                title: id.to_string(),
                description: String::new(),
                hidden,
                advancement_type: AdvancementType::Task,
            },
            requirements,
        }
    }

    // ==================== build_form hidden/earned filtering ====================
    // Covers GeyserMC/Geyser@1e448d692 ("Fix: Keep completed hidden advancements in the
    // advancements list", #6616).

    #[test]
    fn test_build_form_excludes_unearned_hidden_root() {
        let cache = AdvancementsCache::new();
        cache.add_advancement(root_advancement(
            "secret",
            true,
            vec![vec!["criterion".to_string()]],
        ));
        // No progress recorded - unearned.
        assert!(cache.build_form().is_empty());
    }

    #[test]
    fn test_build_form_includes_earned_hidden_root() {
        let cache = AdvancementsCache::new();
        cache.add_advancement(root_advancement(
            "secret",
            true,
            vec![vec!["criterion".to_string()]],
        ));
        cache.update_progress("secret", HashMap::from([("criterion".to_string(), 1234)]));
        assert_eq!(cache.build_form().len(), 1);
    }

    #[test]
    fn test_build_form_includes_visible_unearned_root() {
        // Baseline: a non-hidden root is unaffected by the earned check.
        let cache = AdvancementsCache::new();
        cache.add_advancement(root_advancement("visible", false, vec![]));
        assert_eq!(cache.build_form().len(), 1);
    }

    #[test]
    fn test_category_id() {
        let cache = AdvancementsCache::new();

        cache.set_current_advancement_category_id(Some("minecraft:story/root".to_string()));
        assert_eq!(
            cache.current_advancement_category_id(),
            Some("minecraft:story/root".to_string())
        );

        cache.set_current_advancement_category_id(None);
        assert!(cache.current_advancement_category_id().is_none());
    }
}
