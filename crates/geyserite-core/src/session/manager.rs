//! Session manager - tracks all connected sessions
//!
//! Ported from: org/geysermc/geyser/session/SessionManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/SessionManager.java

use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use dashmap::mapref::entry::Entry;
use dashmap::DashMap;
use uuid::Uuid;

use geyserite_api::GeyserConnection;

use super::GeyserSession;

/// Maximum connections per IP address
const MAX_CONNECTIONS_PER_IP: u32 = 3;

/// Manages all connected sessions
pub struct SessionManager {
    /// Sessions that are still authenticating (pending)
    pending_sessions: DashMap<u64, Arc<GeyserSession>>,
    /// Sessions that are fully connected (logged into Java server)
    sessions: DashMap<Uuid, Arc<GeyserSession>>,
    /// Sessions indexed by XUID for quick lookup
    sessions_by_xuid: DashMap<String, Arc<GeyserSession>>,
    /// Track connections per IP for rate limiting
    connections_per_ip: DashMap<IpAddr, AtomicU32>,
    /// Next session ID
    next_session_id: AtomicU32,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            pending_sessions: DashMap::new(),
            sessions: DashMap::new(),
            sessions_by_xuid: DashMap::new(),
            connections_per_ip: DashMap::new(),
            next_session_id: AtomicU32::new(1),
        }
    }

    /// Generate a new unique session ID
    pub fn next_session_id(&self) -> u32 {
        self.next_session_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Check if too many connections from this IP
    ///
    /// Based on Java's `reachedMaxConnectionsPerAddress`
    pub fn reached_max_connections(&self, session: &GeyserSession) -> bool {
        let ip = session.address().ip();
        let entry = self.connections_per_ip.entry(ip).or_insert_with(|| AtomicU32::new(0));
        entry.load(Ordering::Relaxed) >= MAX_CONNECTIONS_PER_IP
    }

    /// Increment connection count for an IP
    pub fn increment_connection_count(&self, ip: IpAddr) {
        self.connections_per_ip
            .entry(ip)
            .or_insert_with(|| AtomicU32::new(0))
            .fetch_add(1, Ordering::Relaxed);
    }

    /// Decrement connection count for an IP
    pub fn decrement_connection_count(&self, ip: IpAddr) {
        // Removed through the entry: the map would wait forever for the lock this already holds
        if let Entry::Occupied(count) = self.connections_per_ip.entry(ip) {
            if count.get().fetch_sub(1, Ordering::Relaxed) <= 1 {
                count.remove();
            }
        }
    }

    /// Get the rate limiter multiplier for an address
    ///
    /// Returns a higher multiplier for addresses with active sessions,
    /// allowing them more packets per time period.
    ///
    /// Based on Java's `getAddressMultiplier`
    pub fn get_address_multiplier(&self, address: &IpAddr) -> usize {
        if let Some(count) = self.connections_per_ip.get(address) {
            let active_connections = count.load(Ordering::Relaxed);
            // More connections = higher multiplier (more lenient rate limiting)
            (active_connections as usize).max(1)
        } else {
            1
        }
    }

    /// Check if an XUID is already pending or connected
    ///
    /// Based on Java's `isXuidAlreadyPending`
    pub fn is_xuid_pending(&self, xuid: &str) -> bool {
        // Check pending sessions
        for session in self.pending_sessions.iter() {
            if session.value().xuid().as_deref() == Some(xuid) {
                return true;
            }
        }
        false
    }

    /// Get a session by XUID
    pub fn session_by_xuid(&self, xuid: &str) -> Option<Arc<GeyserSession>> {
        self.sessions_by_xuid.get(xuid).map(|r| r.clone())
    }

    /// Add a pending session (still authenticating)
    pub fn add_pending_session(&self, session: Arc<GeyserSession>) {
        let ip = session.address().ip();
        self.increment_connection_count(ip);
        self.pending_sessions.insert(session.geyser_id(), session);
    }

    /// Remove a pending session
    pub fn remove_pending_session(&self, geyser_id: u64) -> Option<Arc<GeyserSession>> {
        if let Some((_, session)) = self.pending_sessions.remove(&geyser_id) {
            let ip = session.address().ip();
            self.decrement_connection_count(ip);
            Some(session)
        } else {
            None
        }
    }

    /// Promote a pending session to a full session (after Java login)
    pub fn add_session(&self, uuid: Uuid, xuid: Option<String>, session: Arc<GeyserSession>) {
        self.pending_sessions.remove(&session.geyser_id());
        self.sessions.insert(uuid, session.clone());
        if let Some(xuid) = xuid {
            self.sessions_by_xuid.insert(xuid, session);
        }
    }

    /// Remove a full session
    pub fn remove_session(&self, uuid: &Uuid) -> Option<Arc<GeyserSession>> {
        if let Some((_, session)) = self.sessions.remove(uuid) {
            let ip = session.address().ip();
            self.decrement_connection_count(ip);
            // Also remove from xuid map
            if let Some(xuid) = session.xuid() {
                self.sessions_by_xuid.remove(&xuid);
            }
            Some(session)
        } else {
            None
        }
    }

    /// Get a session by UUID
    pub fn get_session(&self, uuid: &Uuid) -> Option<Arc<GeyserSession>> {
        self.sessions.get(uuid).map(|r| r.clone())
    }

    /// Get a pending session by Geyser ID
    pub fn get_pending_session(&self, geyser_id: u64) -> Option<Arc<GeyserSession>> {
        self.pending_sessions.get(&geyser_id).map(|r| r.clone())
    }

    /// Get all active sessions (both pending and connected)
    pub fn all_sessions(&self) -> Vec<Arc<GeyserSession>> {
        let mut sessions: Vec<_> = self.sessions.iter().map(|r| r.value().clone()).collect();
        sessions.extend(self.pending_sessions.iter().map(|r| r.value().clone()));
        sessions
    }

    /// Get the number of active sessions (fully connected)
    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    /// Get the number of pending sessions
    pub fn pending_count(&self) -> usize {
        self.pending_sessions.len()
    }

    /// Get total connection count
    pub fn total_count(&self) -> usize {
        self.sessions.len() + self.pending_sessions.len()
    }

    /// Disconnect all sessions
    pub async fn disconnect_all(&self, reason: &str) {
        // Disconnect all pending sessions
        for entry in self.pending_sessions.iter() {
            entry.value().disconnect(reason);
        }
        self.pending_sessions.clear();

        // Disconnect all active sessions
        for entry in self.sessions.iter() {
            entry.value().disconnect(reason);
        }
        self.sessions.clear();
        self.sessions_by_xuid.clear();
        self.connections_per_ip.clear();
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

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs in a thread of its own, because a lock taken twice hangs instead of failing.
    #[test]
    fn the_last_connection_of_an_address_can_leave() {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let manager = SessionManager::new();
            let ip = IpAddr::from([192, 0, 2, 1]);
            manager.increment_connection_count(ip);
            manager.increment_connection_count(ip);
            manager.decrement_connection_count(ip);
            let one_left = manager.connections_per_ip.contains_key(&ip);
            manager.decrement_connection_count(ip);
            let none_left = manager.connections_per_ip.is_empty();
            // Nothing to count down any more
            manager.decrement_connection_count(ip);
            let _ = done.send((one_left, none_left));
        });
        assert_eq!(finished.recv_timeout(std::time::Duration::from_secs(5)), Ok((true, true)));
    }
}
