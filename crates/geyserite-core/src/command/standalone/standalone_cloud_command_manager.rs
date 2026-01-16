//! Standalone command manager
//!
//! Ported from: org/geysermc/geyser/command/standalone/StandaloneCloudCommandManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/standalone/StandaloneCloudCommandManager.java
//!
//! Command manager for Geyser Standalone that handles permissions via permissions.yml

use std::collections::HashSet;
use crate::command::GeyserCommandSource;

/// Permission checker function type
pub type PermissionChecker = Box<dyn Fn(&dyn GeyserCommandSource, &str) -> Option<bool> + Send + Sync>;

/// Command manager for standalone Geyser
pub struct StandaloneCloudCommandManager {
    /// Permission checkers registered by extensions
    permission_checkers: Vec<PermissionChecker>,

    /// Permissions granted to all connections by default
    base_permissions: HashSet<String>,

    /// Permissions denied to all connections by default
    base_denied_permissions: HashSet<String>,
}

impl StandaloneCloudCommandManager {
    /// Creates a new standalone command manager
    pub fn new() -> Self {
        Self {
            permission_checkers: Vec::new(),
            base_permissions: HashSet::new(),
            base_denied_permissions: HashSet::new(),
        }
    }

    /// Adds a permission checker
    pub fn add_permission_checker(&mut self, checker: PermissionChecker) {
        self.permission_checkers.push(checker);
    }

    /// Registers a permission with default state
    pub fn register_permission(&mut self, permission: String, default_value: bool) {
        if default_value {
            self.base_denied_permissions.remove(&permission);
            self.base_permissions.insert(permission);
        } else {
            self.base_permissions.remove(&permission);
            self.base_denied_permissions.insert(permission);
        }
    }

    /// Checks if a command source has a permission
    pub fn has_permission(&self, source: &dyn GeyserCommandSource, permission: &str) -> bool {
        // Console always has permission
        if source.is_console() {
            return true;
        }

        // Empty permission means no requirement
        if permission.is_empty() {
            return true;
        }

        // Check custom permission checkers first
        for checker in &self.permission_checkers {
            if let Some(result) = checker(source, permission) {
                return result;
            }
        }

        // Check denied list
        if self.base_denied_permissions.contains(permission) {
            return false;
        }

        // Check granted list
        self.base_permissions.contains(permission)
    }
}

impl Default for StandaloneCloudCommandManager {
    fn default() -> Self {
        Self::new()
    }
}
