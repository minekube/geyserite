//! Permission checking system
//!
//! Ported from: org/geysermc/geyser/api/permission/PermissionChecker.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/permission/PermissionChecker.java

use crate::command::CommandSource;
use crate::util::TriState;

/// Something capable of checking if a CommandSource has a permission
///
/// This is a functional interface for permission checking.
pub trait PermissionChecker: Send + Sync {
    /// Checks if the given source has a permission
    ///
    /// # Arguments
    /// * `source` - The CommandSource whose permissions should be queried
    /// * `permission` - The permission node to check
    ///
    /// # Returns
    /// A TriState as the value of the node:
    /// - TriState::NotSet generally means that the permission node itself was not found,
    ///   and the source does not have such permission
    /// - TriState::True and TriState::False represent explicitly set values
    fn has_permission(&self, source: &dyn CommandSource, permission: &str) -> TriState;
}
