//! Permissions related to Geyser
//!
//! Ported from: org/geysermc/geyser/Permissions.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/Permissions.java

use crate::util::TriState;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Permission registry for Geyser
pub struct Permissions;

impl Permissions {
    /// Permission to check for Geyser updates
    pub const CHECK_UPDATE: &'static str = "geyser.update";

    /// Permission to access server settings
    pub const SERVER_SETTINGS: &'static str = "geyser.settings.server";

    /// Get all registered permissions with their defaults
    ///
    /// Note: `geyser.settings.gamerules` was removed upstream when the gamerule
    /// editing UI moved from the general settings form (which never actually
    /// applied edits - see `crate::util::settings_utils` for why) to a
    /// dedicated `/geyser gamerule` command backed by new Java protocol
    /// packets. Porting that replacement is deferred (see that same comment),
    /// so this permission is removed here too rather than left pointing at a
    /// feature that no longer exists.
    pub fn all_permissions() -> &'static HashMap<String, TriState> {
        static PERMISSIONS: OnceLock<HashMap<String, TriState>> = OnceLock::new();
        PERMISSIONS.get_or_init(|| {
            let mut perms = HashMap::new();
            perms.insert(Self::CHECK_UPDATE.to_string(), TriState::NotSet);
            perms.insert(Self::SERVER_SETTINGS.to_string(), TriState::NotSet);
            perms
        })
    }

    /// Get a permission's default value
    pub fn get_default(permission: &str) -> Option<TriState> {
        Self::all_permissions().get(permission).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_permissions_defined() {
        assert_eq!(Permissions::CHECK_UPDATE, "geyser.update");
        assert_eq!(Permissions::SERVER_SETTINGS, "geyser.settings.server");
    }

    #[test]
    fn test_all_permissions() {
        let perms = Permissions::all_permissions();
        assert_eq!(perms.len(), 2);
        assert!(perms.contains_key(Permissions::CHECK_UPDATE));
        assert!(perms.contains_key(Permissions::SERVER_SETTINGS));
    }

    #[test]
    fn test_get_default() {
        assert_eq!(
            Permissions::get_default(Permissions::CHECK_UPDATE),
            Some(TriState::NotSet)
        );
        assert_eq!(
            Permissions::get_default(Permissions::SERVER_SETTINGS),
            Some(TriState::NotSet)
        );
        assert_eq!(Permissions::get_default("unknown.permission"), None);
    }

    #[test]
    fn test_default_values() {
        let perms = Permissions::all_permissions();
        for value in perms.values() {
            assert_eq!(*value, TriState::NotSet);
        }
    }
}
