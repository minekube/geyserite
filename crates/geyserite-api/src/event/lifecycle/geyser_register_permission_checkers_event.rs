//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserRegisterPermissionCheckersEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserRegisterPermissionCheckersEvent.java

use std::sync::Arc;

use crate::event::Event;
use crate::permission::PermissionChecker;

/// Fired before the commands are defined, to decide about permissions in other ways than with
/// `permissions.yml`. The first checker with an opinion counts.
#[derive(Default)]
pub struct GeyserRegisterPermissionCheckersEvent {
    checkers: Vec<Arc<dyn PermissionChecker>>,
}

impl Event for GeyserRegisterPermissionCheckersEvent {}

impl GeyserRegisterPermissionCheckersEvent {
    pub fn register(&mut self, checker: Arc<dyn PermissionChecker>) {
        self.checkers.push(checker);
    }

    pub fn into_checkers(self) -> Vec<Arc<dyn PermissionChecker>> {
        self.checkers
    }
}
