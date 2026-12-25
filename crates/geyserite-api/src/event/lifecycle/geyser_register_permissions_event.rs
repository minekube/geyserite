//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserRegisterPermissionsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserRegisterPermissionsEvent.java

use crate::event::Event;
use crate::util::TriState;

/// Fired once Geyser is started, to gather permissions and whether players have them by default.
#[derive(Debug, Default)]
pub struct GeyserRegisterPermissionsEvent {
    permissions: Vec<(String, TriState)>,
}

impl Event for GeyserRegisterPermissionsEvent {}

impl GeyserRegisterPermissionsEvent {
    /// Registers a permission. With [`TriState::True`] all players have it by default, with
    /// [`TriState::False`] none, and with [`TriState::NotSet`] only operators, which Geyser Standalone
    /// doesn't have.
    pub fn register(&mut self, permission: impl Into<String>, default_value: TriState) {
        self.permissions.push((permission.into(), default_value));
    }

    /// What was registered. The last default of a permission counts.
    pub fn permissions(&self) -> &[(String, TriState)] {
        &self.permissions
    }
}
