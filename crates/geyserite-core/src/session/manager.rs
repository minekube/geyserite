//! Session manager - tracks all connected sessions
//!
//! Ported from: org/geysermc/geyser/session/SessionManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/SessionManager.java

use std::sync::Arc;

use dashmap::DashMap;
use uuid::Uuid;

use super::GeyserSession;

/// Knows all players
#[derive(Default)]
pub struct SessionManager {
    /// The players who logged in, but didn't join a Java server yet and have no UUID because of it
    pending_sessions: DashMap<u64, Arc<GeyserSession>>,
    /// The players who are in the game
    sessions: DashMap<Uuid, Arc<GeyserSession>>,
}

impl SessionManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a player with this Xbox account logged in, but is not in the game yet
    pub fn is_xuid_already_pending(&self, xuid: &str) -> bool {
        self.pending_sessions.iter().any(|session| session.xuid().as_deref() == Some(xuid))
    }

    /// The player in the game with this Xbox account
    pub fn session_by_xuid(&self, xuid: &str) -> Option<Arc<GeyserSession>> {
        self.sessions.iter().find(|session| session.xuid().as_deref() == Some(xuid)).map(|session| session.value().clone())
    }

    /// Called once the player logged in to Geyser
    pub fn add_pending_session(&self, session: Arc<GeyserSession>) {
        self.pending_sessions.insert(session.geyser_id(), session);
    }

    /// Called once the player logged in to their Java server
    pub fn add_session(&self, uuid: Uuid, session: Arc<GeyserSession>) {
        self.pending_sessions.remove(&session.geyser_id());
        // Whoever was still here as that player is about to be kicked by the Java server
        self.sessions.insert(uuid, session);
    }

    /// Removes a session, but not another one that has taken over its UUID
    pub fn remove_session(&self, session: &GeyserSession) {
        let same = |_: &Uuid, other: &Arc<GeyserSession>| other.geyser_id() == session.geyser_id();
        if self.sessions.remove_if(&session.player_uuid(), same).is_none() {
            self.pending_sessions.remove(&session.geyser_id());
        }
    }

    /// Get a session by UUID
    pub fn get_session(&self, uuid: &Uuid) -> Option<Arc<GeyserSession>> {
        self.sessions.get(uuid).map(|r| r.clone())
    }

    /// All players, no matter if they are in the game already
    pub fn all_sessions(&self) -> Vec<Arc<GeyserSession>> {
        let mut sessions: Vec<_> = self.pending_sessions.iter().map(|session| session.value().clone()).collect();
        sessions.extend(self.sessions.iter().map(|session| session.value().clone()));
        sessions
    }

    /// Get the number of active sessions (fully connected)
    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    /// The number of players, no matter if they are in the game already
    pub fn size(&self) -> usize {
        self.pending_sessions.len() + self.sessions.len()
    }

    /// Disconnects everybody, with a text in their own language
    pub fn disconnect_all(&self, message: &str) {
        for session in self.all_sessions() {
            session.disconnect(&session.translate(message));
        }
    }

    /// Get all connected sessions as an iterable
    ///
    /// Returns a reference to the DashMap for iteration
    pub fn sessions(&self) -> &DashMap<Uuid, Arc<GeyserSession>> {
        &self.sessions
    }

    /// Iterate over all connected sessions (excluding pending)
    ///
    /// Used for broadcasting packets to all players.
    pub fn for_each_session<F>(&self, mut f: F)
    where
        F: FnMut(&Arc<GeyserSession>),
    {
        for entry in self.sessions.iter() {
            f(entry.value());
        }
    }

    /// Iterate over all connected sessions except the one with the given UUID
    ///
    /// Used for broadcasting packets to all other players.
    pub fn for_each_session_except<F>(&self, exclude_uuid: Option<Uuid>, mut f: F)
    where
        F: FnMut(&Arc<GeyserSession>),
    {
        for entry in self.sessions.iter() {
            if Some(*entry.key()) != exclude_uuid {
                f(entry.value());
            }
        }
    }

    /// Broadcast an emote to all sessions except the source
    ///
    /// Based on BedrockEmoteTranslator.playEmote from Java Geyser.
    pub fn broadcast_emote(
        &self,
        source_uuid: Option<Uuid>,
        java_entity_id: i32,
        xuid: &str,
        emote_id: &str,
        emote_duration: i32,
    ) {
        use bedrock_protocol_rs::packet::{EmotePacket, EmoteFlag};

        let xuid = xuid.to_string();
        let emote_id = emote_id.to_string();

        self.for_each_session_except(source_uuid, |session| {
            if session.is_closed() {
                return;
            }

            // Look up the entity by Java ID in this session's entity cache
            let entity_cache = session.entity_cache();
            let cache_read = entity_cache.read();

            if let Some(entity) = cache_read.get_entity_by_java_id(java_entity_id) {
                // Send emote packet to this session
                let packet = EmotePacket {
                    runtime_entity_id: entity.geyser_id(),
                    emote_id: emote_id.clone(),
                    emote_duration: emote_duration as u32,
                    xuid: xuid.clone(),
                    platform_id: String::new(),
                    flags: {
                        let mut flags = std::collections::HashSet::new();
                        flags.insert(EmoteFlag::ServerSide);
                        flags
                    },
                };
                session.send_packet(&packet);
            }
        });

        tracing::debug!(
            "Broadcast emote {} to {} sessions (source java_id={})",
            emote_id,
            self.session_count().saturating_sub(1),
            java_entity_id
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_reconnect_takes_over_the_uuid_of_the_old_connection() {
        let manager = SessionManager::new();
        let uuid = Uuid::from_u128(7);
        let [old, new] = [GeyserSession::for_test().await, GeyserSession::for_test().await].map(Arc::new);
        for session in [&old, &new] {
            session.set_uuid(uuid);
            manager.add_pending_session(session.clone());
        }
        manager.add_session(uuid, old.clone());
        assert_eq!((manager.session_count(), manager.size()), (1, 2));

        manager.add_session(uuid, new.clone());
        manager.remove_session(&old);
        assert!(Arc::ptr_eq(&manager.get_session(&uuid).unwrap(), &new));

        manager.remove_session(&new);
        assert_eq!(manager.size(), 0);
    }

    #[tokio::test]
    async fn everybody_can_be_disconnected() {
        let manager = SessionManager::new();
        let [pending, playing] = [GeyserSession::for_test().await, GeyserSession::for_test().await].map(Arc::new);
        manager.add_pending_session(pending.clone());
        manager.add_session(Uuid::from_u128(1), playing.clone());

        manager.disconnect_all("geyser.core.shutdown.kick.message");
        for session in [pending, playing] {
            assert!(session.is_closed());
            let sent = session.sent_packets.lock();
            let reason = crate::text::GeyserLocale::get_player_locale_string("geyser.core.shutdown.kick.message", &session.locale(), &[]);
            assert!(sent.last().unwrap().windows(reason.len()).any(|part| part == reason.as_bytes()));
        }
    }
}
