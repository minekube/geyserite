//! Fired when a Bedrock player performs an emote, before others see it
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/ClientEmoteEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/ClientEmoteEvent.java

use crate::connection::GeyserConnection;
use crate::Event;

/// Fired when a Bedrock player performs an emote, before others see it
pub struct ClientEmoteEvent {
    connection: Box<dyn GeyserConnection>,
    emote_id: String,
    silent: bool,
    cancelled: bool,
}

impl ClientEmoteEvent {
    pub fn new(connection: Box<dyn GeyserConnection>, emote_id: String) -> Self {
        Self { connection, emote_id, silent: false, cancelled: false }
    }

    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }

    /// The emote as the client sent it. It doesn't have to exist.
    pub fn emote_id(&self) -> &str {
        &self.emote_id
    }

    /// Whether the emote is not announced in the chat
    pub fn silent(&self) -> bool {
        self.silent
    }

    pub fn set_silent(&mut self, silent: bool) {
        self.silent = silent;
    }

    /// Whether other players don't see the emote. The player themselves always does.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    pub fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

impl Event for ClientEmoteEvent {}
