//! Code of conduct manager
//!
//! Ported from: org/geysermc/geyser/util/CodeOfConductManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/CodeOfConductManager.java

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

/// Manager for tracking player acceptance of server codes of conduct
///
/// Ported from: org/geysermc/geyser/util/CodeOfConductManager.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/CodeOfConductManager.java
#[derive(Debug)]
pub struct CodeOfConductManager {
    /// Map of player XUID to the hash of accepted code of conduct
    player_accepted_codes: RwLock<HashMap<String, i32>>,
    /// Whether the data has been modified since last save
    dirty: RwLock<bool>,
    /// Path to save file
    save_path: PathBuf,
}

impl CodeOfConductManager {
    /// Default save path relative to config directory
    pub const SAVE_PATH: &'static str = "cache/codeofconducts.json";

    /// Create a new code of conduct manager
    pub fn new(config_dir: PathBuf) -> Self {
        let save_path = config_dir.join(Self::SAVE_PATH);
        let mut manager = Self {
            player_accepted_codes: RwLock::new(HashMap::new()),
            dirty: RwLock::new(false),
            save_path,
        };
        manager.load();
        manager
    }

    /// Load saved code of conduct acceptances from disk
    fn load(&mut self) {
        if self.save_path.exists() && self.save_path.is_file() {
            tracing::debug!("Loading codeofconducts.json");
            
            if let Ok(content) = std::fs::read_to_string(&self.save_path) {
                if let Ok(data) = serde_json::from_str::<HashMap<String, i32>>(&content) {
                    *self.player_accepted_codes.write().unwrap() = data;
                } else {
                    tracing::error!("Failed to parse code of conduct cache");
                }
            } else {
                tracing::error!("Failed to read code of conduct cache");
            }
        } else {
            tracing::debug!("codeofconducts.json not found, not loading");
        }
    }

    /// Check if a player has accepted the given code of conduct
    pub fn has_accepted_code_of_conduct(&self, xuid: &str, code_of_conduct: &str) -> bool {
        let hash = hash_string(code_of_conduct);
        let codes = self.player_accepted_codes.read().unwrap();
        codes.get(xuid).copied() == Some(hash)
    }

    /// Save that a player has accepted a code of conduct
    pub fn save_code_of_conduct_accepted(&self, xuid: &str, code_of_conduct: &str) {
        let hash = hash_string(code_of_conduct);
        {
            let mut codes = self.player_accepted_codes.write().unwrap();
            codes.insert(xuid.to_string(), hash);
        }
        *self.dirty.write().unwrap() = true;
    }

    /// Save the current state to disk if dirty
    pub fn save(&self) {
        let dirty = *self.dirty.read().unwrap();
        if dirty {
            tracing::debug!("Saving codeofconducts.json");
            
            // Ensure parent directory exists
            if let Some(parent) = self.save_path.parent() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    tracing::error!("Failed to create cache directory: {}", e);
                    return;
                }
            }
            
            let codes = self.player_accepted_codes.read().unwrap();
            match serde_json::to_string(&*codes) {
                Ok(json) => {
                    if let Err(e) = std::fs::write(&self.save_path, json) {
                        tracing::error!("Failed to write code of conduct cache: {}", e);
                    } else {
                        *self.dirty.write().unwrap() = false;
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to serialize code of conduct cache: {}", e);
                }
            }
        }
    }

    /// Clear all saved acceptances
    pub fn clear(&self) {
        self.player_accepted_codes.write().unwrap().clear();
        *self.dirty.write().unwrap() = true;
    }

    /// Get the number of saved acceptances
    pub fn count(&self) -> usize {
        self.player_accepted_codes.read().unwrap().len()
    }
}

/// Hash a string using Java-compatible hashCode algorithm
fn hash_string(s: &str) -> i32 {
    let mut h: i32 = 0;
    for c in s.chars() {
        h = h.wrapping_mul(31).wrapping_add(c as i32);
    }
    h
}

/// Global instance holder
static INSTANCE: std::sync::OnceLock<Arc<CodeOfConductManager>> = std::sync::OnceLock::new();

/// Load the global instance
pub fn load(config_dir: PathBuf) {
    let _ = INSTANCE.set(Arc::new(CodeOfConductManager::new(config_dir)));
}

/// Get the global instance
pub fn get_instance() -> Option<Arc<CodeOfConductManager>> {
    INSTANCE.get().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_string() {
        // Test that hash matches Java's String.hashCode()
        assert_eq!(hash_string(""), 0);
        assert_eq!(hash_string("a"), 97);
        assert_eq!(hash_string("hello"), 99162322);
    }

    #[test]
    fn test_code_of_conduct_in_memory() {
        // Test in-memory operations without file system
        let manager = CodeOfConductManager {
            player_accepted_codes: RwLock::new(HashMap::new()),
            dirty: RwLock::new(false),
            save_path: PathBuf::from("/nonexistent"),
        };

        let xuid = "1234567890";
        let code = "Be nice to everyone!";

        // Initially not accepted
        assert!(!manager.has_accepted_code_of_conduct(xuid, code));

        // Accept and verify
        manager.save_code_of_conduct_accepted(xuid, code);
        assert!(manager.has_accepted_code_of_conduct(xuid, code));

        // Different code should not be accepted
        assert!(!manager.has_accepted_code_of_conduct(xuid, "Different code"));
    }
}
