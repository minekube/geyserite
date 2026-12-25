//! Called when a Bedrock player performs an emote, before other players see it
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/ClientEmoteEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/ClientEmoteEvent.java

use crate::Event;

/// The player always sees their own emote, even if this event is cancelled
pub struct ClientEmoteEvent {
    player_geyser_id: u64,
    emote_id: String,
    silent: bool,
    cancelled: bool,
}

impl ClientEmoteEvent {
    pub fn new(player_geyser_id: u64, emote_id: String) -> Self {
        Self { player_geyser_id, emote_id, silent: false, cancelled: false }
    }

    /// The session of the player, like in the other events that core fires
    pub fn player_geyser_id(&self) -> u64 {
        self.player_geyser_id
    }

    /// Sent by the client as it is, so this may not be an emote that exists
    pub fn emote_id(&self) -> &str {
        &self.emote_id
    }

    /// Whether the emote is played without announcing it in the chat
    pub fn silent(&self) -> bool {
        self.silent
    }

    pub fn set_silent(&mut self, silent: bool) {
        self.silent = silent;
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    pub fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

impl Event for ClientEmoteEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
}
