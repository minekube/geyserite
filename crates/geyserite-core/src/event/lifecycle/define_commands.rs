//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCommandsEvent.java
//! Ported from: org/geysermc/geyser/event/type/GeyserDefineCommandsEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineCommandsEvent.java

use std::sync::Arc;

use geyserite_api::event::Event;

use crate::command::GeyserCommand;

/// Fired when the commands are defined. Extensions add theirs here.
pub struct GeyserDefineCommandsEvent {
    built_in: Vec<Arc<GeyserCommand>>,
    registered: Vec<GeyserCommand>,
}

impl Event for GeyserDefineCommandsEvent {}

impl GeyserDefineCommandsEvent {
    pub(crate) fn new(built_in: Vec<Arc<GeyserCommand>>) -> Self {
        Self { built_in, registered: Vec::new() }
    }

    /// Registers a command of an extension, see
    /// [`extension_command`](crate::extension::command::extension_command).
    ///
    /// # Panics
    /// If it isn't one of an extension.
    pub fn register(&mut self, command: GeyserCommand) {
        assert!(command.extension.is_some(), "Expected a command of an extension, but got {}", command.name);
        self.registered.push(command);
    }

    /// The commands that come with Geyser.
    pub fn commands(&self) -> &[Arc<GeyserCommand>] {
        &self.built_in
    }

    pub(crate) fn into_registered(self) -> Vec<GeyserCommand> {
        self.registered
    }
}
