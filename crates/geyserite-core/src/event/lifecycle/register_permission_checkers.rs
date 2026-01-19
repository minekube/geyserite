//! Permission checker registration event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserRegisterPermissionCheckersEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserRegisterPermissionCheckersEvent.java

use geyserite_api::event::Event;
use std::sync::Arc;

// PermissionChecker type uses dynamic typing since the permission system varies by platform.
// In Java, PermissionChecker is a functional interface that checks player permissions.
// We use a type-erased approach to allow flexible permission implementations.
type PermissionChecker = dyn std::any::Any + Send + Sync;

/// Fired by any permission manager implementations that wish to add support for custom permission checking.
///
/// This event is not guaranteed to be fired - it is currently only fired on Geyser-Standalone.
///
/// Subscribing to this event with an earlier post order and registering a PermissionChecker
/// will result in that checker having a higher priority than others.
pub trait GeyserRegisterPermissionCheckersEvent: Event {
    /// Register a permission checker
    fn register(&mut self, checker: Arc<PermissionChecker>);
}

/// Default implementation of GeyserRegisterPermissionCheckersEvent
#[derive(Debug)]
pub struct GeyserRegisterPermissionCheckersEventImpl {
    /// Registered permission checkers
    pub checkers: Vec<Arc<PermissionChecker>>,
}

impl GeyserRegisterPermissionCheckersEventImpl {
    /// Create a new register permission checkers event
    pub fn new() -> Self {
        Self {
            checkers: Vec::new(),
        }
    }
}

impl Default for GeyserRegisterPermissionCheckersEventImpl {
    fn default() -> Self {
        Self::new()
    }
}

impl Event for GeyserRegisterPermissionCheckersEventImpl {}

impl GeyserRegisterPermissionCheckersEvent for GeyserRegisterPermissionCheckersEventImpl {
    fn register(&mut self, checker: Arc<PermissionChecker>) {
        self.checkers.push(checker);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_permission_checker() {
        let mut event = GeyserRegisterPermissionCheckersEventImpl::new();
        let checker = Arc::new("test_checker".to_string()) as Arc<PermissionChecker>;

        event.register(checker.clone());

        assert_eq!(event.checkers.len(), 1);
    }

    #[test]
    fn test_multiple_checkers() {
        let mut event = GeyserRegisterPermissionCheckersEventImpl::new();

        event.register(Arc::new("checker1".to_string()) as Arc<PermissionChecker>);
        event.register(Arc::new("checker2".to_string()) as Arc<PermissionChecker>);
        event.register(Arc::new("checker3".to_string()) as Arc<PermissionChecker>);

        assert_eq!(event.checkers.len(), 3);
    }
}

