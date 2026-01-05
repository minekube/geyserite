//! Geyser session - represents a connected Bedrock client
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java
//!
//! This is one of the largest files in Geyser (~3000 lines). The Rust version
//! uses composition and splits functionality across multiple modules.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use bedrockrs_proto::connection::Connection;
use parking_lot::RwLock;
use uuid::Uuid;

use geyserite_api::GeyserConnection;

use super::cache::{ChunkCache, EntityCache};
use crate::network::{DownstreamSession, UpstreamSession};

/// Counter for generating unique Geyser session IDs
static GEYSER_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Represents a connected Bedrock client
///
/// This is the main bridge between the Bedrock client and Java server.
/// Each field that needs interior mutability uses fine-grained locking
/// to maximize concurrency.
///
/// Based on Java's GeyserSession which has:
/// - upstream: UpstreamSession (Bedrock client connection)
/// - downstream: DownstreamSession (Java server connection, to be added)
/// - Various caches for entities, chunks, inventory, etc.
pub struct GeyserSession {
    /// Unique ID for this Geyser session (not the player UUID)
    geyser_id: u64,
    /// The player's UUID (assigned after Java login)
    uuid: RwLock<Option<Uuid>>,
    /// The player's Xbox UID
    xuid: RwLock<Option<String>>,
    /// The player's username
    username: RwLock<String>,

    /// The upstream connection to the Bedrock client
    /// Based on Java's `private final UpstreamSession upstream;`
    upstream: RwLock<UpstreamSession>,

    // Connection state
    /// Whether the session is closed
    closed: AtomicBool,
    /// Whether the player has spawned in the world
    spawned: AtomicBool,
    /// Whether the player is logged into the Java server
    logged_in: AtomicBool,
    /// Whether the session is currently logging in
    logging_in: AtomicBool,

    /// The downstream connection to the Java server
    /// Based on Java's `private DownstreamSession downstream;`
    /// Set to Some after connecting to the Java server
    downstream: RwLock<Option<DownstreamSession>>,

    // Caches - each with its own lock for fine-grained concurrency
    /// Chunk cache
    chunk_cache: RwLock<ChunkCache>,
    /// Entity cache
    entity_cache: RwLock<EntityCache>,

    // TODO: Add remaining caches and state
    // inventory_cache: RwLock<InventoryCache>,
    // form_cache: RwLock<FormCache>,
    // tag_cache: RwLock<TagCache>,
    // world_cache: RwLock<WorldCache>,
}

impl GeyserSession {
    /// Create a new session for a connecting Bedrock client
    ///
    /// Based on GeyserSession constructor in Java:
    /// `this.upstream = new UpstreamSession(bedrockServerSession);`
    pub fn new(connection: Connection, protocol_version: i32) -> Self {
        Self {
            geyser_id: GEYSER_ID_COUNTER.fetch_add(1, Ordering::Relaxed),
            uuid: RwLock::new(None),
            xuid: RwLock::new(None),
            username: RwLock::new(String::new()),
            upstream: RwLock::new(UpstreamSession::new(connection, protocol_version)),
            downstream: RwLock::new(None),
            closed: AtomicBool::new(false),
            spawned: AtomicBool::new(false),
            logged_in: AtomicBool::new(false),
            logging_in: AtomicBool::new(false),
            chunk_cache: RwLock::new(ChunkCache::new()),
            entity_cache: RwLock::new(EntityCache::new()),
        }
    }

    /// Get the Geyser session ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }

    /// Get the protocol version
    pub fn protocol_version(&self) -> i32 {
        self.upstream.read().protocol_version()
    }

    /// Set the player UUID after Java login
    pub fn set_uuid(&self, uuid: Uuid) {
        *self.uuid.write() = Some(uuid);
    }

    /// Set the Xbox UID
    pub fn set_xuid(&self, xuid: String) {
        *self.xuid.write() = Some(xuid);
    }

    /// Set the username
    pub fn set_username(&self, username: String) {
        *self.username.write() = username;
    }

    /// Get the username
    pub fn username(&self) -> String {
        self.username.read().clone()
    }

    /// Get the Xbox UID
    pub fn xuid(&self) -> Option<String> {
        self.xuid.read().clone()
    }

    /// Check if the session is closed
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Check if the player has spawned
    pub fn is_spawned(&self) -> bool {
        self.spawned.load(Ordering::Acquire)
    }

    /// Mark the player as spawned
    pub fn set_spawned(&self, spawned: bool) {
        self.spawned.store(spawned, Ordering::Release);
    }

    /// Check if logged into Java server
    pub fn is_logged_in(&self) -> bool {
        self.logged_in.load(Ordering::Acquire)
    }

    /// Mark as logged into Java server
    pub fn set_logged_in(&self, logged_in: bool) {
        self.logged_in.store(logged_in, Ordering::Release);
    }

    /// Check if currently logging in
    pub fn is_logging_in(&self) -> bool {
        self.logging_in.load(Ordering::Acquire)
    }

    /// Mark as logging in
    pub fn set_logging_in(&self, logging_in: bool) {
        self.logging_in.store(logging_in, Ordering::Release);
    }

    /// Get access to the chunk cache
    pub fn chunk_cache(&self) -> &RwLock<ChunkCache> {
        &self.chunk_cache
    }

    /// Get access to the entity cache
    pub fn entity_cache(&self) -> &RwLock<EntityCache> {
        &self.entity_cache
    }

    /// Get the upstream (Bedrock client) session
    ///
    /// Based on Java's `getUpstream()` method
    pub fn upstream(&self) -> &RwLock<UpstreamSession> {
        &self.upstream
    }

    /// Get the client's address
    ///
    /// Based on Java's `return this.upstream.getAddress();`
    pub fn address(&self) -> SocketAddr {
        self.upstream.read().address()
    }

    /// Send a raw packet to the Bedrock client
    ///
    /// Based on Java's `upstream.sendPacket(packet)`
    pub async fn send_upstream_packet_raw(&self, data: &[u8]) -> anyhow::Result<()> {
        self.upstream.read().send_packet_raw(data).await
    }

    /// Send a raw packet immediately to the Bedrock client
    ///
    /// Based on Java's `upstream.sendPacketImmediately(packet)`
    pub async fn send_upstream_packet_immediately_raw(&self, data: &[u8]) -> anyhow::Result<()> {
        self.upstream.read().send_packet_immediately_raw(data).await
    }

    /// Forcibly close the upstream connection
    ///
    /// Based on Java's `forciblyCloseUpstream()` method
    pub async fn forcibly_close_upstream(&self) {
        self.upstream.read().forcibly_close().await;
    }

    /// Get the downstream (Java server) session
    ///
    /// Based on Java's `getDownstream()` method
    /// Returns None if not yet connected to a Java server.
    pub fn downstream(&self) -> &RwLock<Option<DownstreamSession>> {
        &self.downstream
    }

    /// Check if connected to a Java server
    pub fn has_downstream(&self) -> bool {
        self.downstream.read().is_some()
    }

    /// Set the downstream session after connecting to Java server
    ///
    /// Based on Java's connectDownstream() which creates and assigns the downstream
    pub fn set_downstream(&self, downstream: DownstreamSession) {
        *self.downstream.write() = Some(downstream);
    }

    /// Clear the downstream session on disconnect
    pub fn clear_downstream(&self) {
        *self.downstream.write() = None;
    }

    /// Tick - called periodically for session updates
    pub fn tick(&self) {
        // TODO: Implement tick logic
        // - Flush pending packets
        // - Update caches
        // - Process queued actions
    }

    /// Send a chat message to the Java server
    ///
    /// Based on Java's GeyserSession.sendChat() method
    pub fn send_chat(&self, message: &str) {
        // TODO: Send ServerboundChatPacket to Java server
        tracing::debug!("Sending chat message: {}", message);
    }

    /// Send a command to the Java server
    ///
    /// Based on Java's GeyserSession.sendCommand() method
    pub fn send_command(&self, command: &str) {
        // TODO: Send ServerboundChatCommandPacket to Java server
        tracing::debug!("Sending command: /{}", command);
    }

    /// Close this session and disconnect the client
    ///
    /// Based on Java's GeyserSession.disconnect() method
    pub async fn close(&self, reason: &str) {
        if self.closed.swap(true, Ordering::AcqRel) {
            return; // Already closed
        }

        // Get the connection Arc while holding the RwLock briefly
        // Must release parking_lot guard before any await
        let conn_arc = {
            let upstream_guard = self.upstream.read();
            upstream_guard.connection()
            // upstream_guard dropped here
        };

        // Disconnect the Bedrock client
        // TODO: Send DisconnectPacket with reason before closing
        let conn = conn_arc.lock().await;
        conn.close().await;

        // TODO: Disconnect from Java server if connected
        // TODO: Remove from session manager
        // TODO: Fire disconnect event
    }
}

impl GeyserConnection for GeyserSession {
    fn uuid(&self) -> Uuid {
        self.uuid.read().unwrap_or(Uuid::nil())
    }

    fn xuid(&self) -> Option<&str> {
        // Note: This is a simplification - in real impl we'd need to handle lifetimes better
        None
    }

    fn name(&self) -> &str {
        // Note: This is a simplification - in real impl we'd need to handle lifetimes better
        ""
    }

    fn protocol_version(&self) -> i32 {
        self.upstream.read().protocol_version()
    }

    fn is_connected(&self) -> bool {
        !self.is_closed()
    }

    fn disconnect(&self, _reason: &str) {
        self.closed.store(true, Ordering::Release);
        // Note: Actual disconnect is async, this just marks the session as closed
        // The async close() method should be called for proper cleanup
    }

    fn send_message(&self, _message: &str) {
        // TODO: Send text packet to Bedrock client
    }
}
