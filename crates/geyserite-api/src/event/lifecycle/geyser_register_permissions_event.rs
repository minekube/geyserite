//! Geyser register permissions event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserRegisterPermissionsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserRegisterPermissionsEvent.java

use crate::util::TriState;

/// Fired by anything that wishes to gather permission nodes and defaults
///
/// This event is not guaranteed to be fired, as certain Geyser platforms do not have a
/// native permission system. It can be expected to fire on Geyser-Spigot, Geyser-NeoForge,
/// Geyser-Standalone, and Geyser-ViaProxy. It may be fired by a 3rd party regardless of
/// the platform.
pub trait GeyserRegisterPermissionsEvent {
    /// Registers a permission node and its default value with the firer
    ///
    /// - `TriState::True` corresponds to all players having the permission by default.
    /// - `TriState::NotSet` corresponds to only server operators having the permission by default
    ///   (if such a concept exists on the platform).
    /// - `TriState::False` corresponds to no players having the permission by default.
    ///
    /// # Arguments
    /// * `permission` - The permission node to register
    /// * `default_value` - The default value of the node
    fn register(&mut self, permission: String, default_value: TriState);
}
