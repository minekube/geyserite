//! Permission registration event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserRegisterPermissionsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserRegisterPermissionsEvent.java

use crate::util::TriState;
use geyserite_api::event::Event;

/// Fired by anything that wishes to gather permission nodes and defaults.
///
/// This event is not guaranteed to be fired, as certain Geyser platforms do not have
/// a native permission system.
/// It can be expected to fire on Geyser-Standalone.
/// It may be fired by a 3rd party regardless of the platform.
pub trait GeyserRegisterPermissionsEvent: Event {
    /// Registers a permission node and its default value with the firer.
    ///
    /// - [`TriState::True`] corresponds to all players having the permission by default.
    /// - [`TriState::NotSet`] corresponds to only server operators having the permission by default
    ///   (if such a concept exists on the platform).
    /// - [`TriState::False`] corresponds to no players having the permission by default.
    ///
    /// # Arguments
    ///
    /// * `permission` - The permission node to register
    /// * `default_value` - The default value of the node
    fn register(&mut self, permission: String, default_value: TriState);
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mock implementation for testing
    struct MockRegisterPermissionsEvent {
        permissions: Vec<(String, TriState)>,
    }

    impl Event for MockRegisterPermissionsEvent {}

    impl GeyserRegisterPermissionsEvent for MockRegisterPermissionsEvent {
        fn register(&mut self, permission: String, default_value: TriState) {
            self.permissions.push((permission, default_value));
        }
    }

    #[test]
    fn test_register_permission_true() {
        let mut event = MockRegisterPermissionsEvent {
            permissions: vec![],
        };

        event.register("geyser.command.help".to_string(), TriState::True);

        assert_eq!(event.permissions.len(), 1);
        assert_eq!(event.permissions[0].0, "geyser.command.help");
        assert_eq!(event.permissions[0].1, TriState::True);
    }

    #[test]
    fn test_register_permission_not_set() {
        let mut event = MockRegisterPermissionsEvent {
            permissions: vec![],
        };

        event.register("geyser.command.reload".to_string(), TriState::NotSet);

        assert_eq!(event.permissions.len(), 1);
        assert_eq!(event.permissions[0].1, TriState::NotSet);
    }

    #[test]
    fn test_register_permission_false() {
        let mut event = MockRegisterPermissionsEvent {
            permissions: vec![],
        };

        event.register("geyser.restricted".to_string(), TriState::False);

        assert_eq!(event.permissions.len(), 1);
        assert_eq!(event.permissions[0].1, TriState::False);
    }

    #[test]
    fn test_register_multiple_permissions() {
        let mut event = MockRegisterPermissionsEvent {
            permissions: vec![],
        };

        event.register("geyser.command.version".to_string(), TriState::True);
        event.register("geyser.command.stop".to_string(), TriState::NotSet);
        event.register("geyser.admin".to_string(), TriState::False);

        assert_eq!(event.permissions.len(), 3);
        assert_eq!(event.permissions[0].0, "geyser.command.version");
        assert_eq!(event.permissions[1].0, "geyser.command.stop");
        assert_eq!(event.permissions[2].0, "geyser.admin");
    }

    #[test]
    fn test_permission_nodes_are_distinct() {
        let mut event = MockRegisterPermissionsEvent {
            permissions: vec![],
        };

        event.register("geyser.use".to_string(), TriState::True);
        event.register("geyser.admin".to_string(), TriState::False);

        // Verify we can have different defaults for different permissions
        assert_ne!(event.permissions[0].1, event.permissions[1].1);
    }
}
