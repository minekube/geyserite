//! Java Login state packet handler
//!
//! Handles packets received during the Login protocol state.
//! This state occurs after the handshake and before the configuration state.
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/ClientListener.java (login handling)
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/ClientListener.java
//!
//! The login flow:
//! 1. Client sends Handshake (intent=LOGIN)
//! 2. Client sends LoginHello (username, UUID)
//! 3. Server sends LoginCompression (optional - enables compression)
//! 4. Server sends LoginFinished (login success)
//! 5. Client sends LoginAcknowledged
//! 6. Both sides transition to CONFIGURATION state

use std::sync::Arc;

use bytes::{Bytes, BytesMut};
use tracing::{debug, info, warn};

use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::login::{
    ClientboundLoginDisconnectPacket,
    ClientboundLoginHelloPacket,
    ClientboundLoginFinishedPacket,
    ClientboundLoginCompressionPacket,
    ClientboundCustomQueryPacket,
    ServerboundLoginAcknowledgedPacket,
};
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;

use crate::session::GeyserSession;
use crate::geyser::Geyser;

/// Handler for Java Login state packets
///
/// Based on MCProtocolLib's ClientListener login handling.
pub struct JavaLoginHandler {
    session: Arc<GeyserSession>,
}

impl JavaLoginHandler {
    /// Create a new login handler
    pub fn new(session: Arc<GeyserSession>) -> Self {
        Self { session }
    }

    /// Handle an incoming Login state packet
    ///
    /// Returns true if login is complete and we should transition to CONFIGURATION.
    pub async fn handle_packet(&self, id: i32, mut data: Bytes) -> bool {
        let Some(registry) = MINECRAFT_CODEC.get_registry(ProtocolState::Login) else {
            warn!("No Login state registry found");
            return false;
        };

        // Dispatch based on packet ID
        if Some(id) == registry.get_clientbound_id::<ClientboundLoginDisconnectPacket>() {
            self.handle_login_disconnect(&mut data);
            false
        } else if Some(id) == registry.get_clientbound_id::<ClientboundLoginHelloPacket>() {
            self.handle_encryption_request(&mut data);
            false
        } else if Some(id) == registry.get_clientbound_id::<ClientboundLoginFinishedPacket>() {
            self.handle_login_finished(&mut data).await
        } else if Some(id) == registry.get_clientbound_id::<ClientboundLoginCompressionPacket>() {
            self.handle_login_compression(&mut data).await;
            false
        } else if Some(id) == registry.get_clientbound_id::<ClientboundCustomQueryPacket>() {
            self.handle_custom_query(&mut data);
            false
        } else {
            debug!("Unhandled Login packet ID: 0x{:02X}", id);
            false
        }
    }

    /// Handle login disconnect
    ///
    /// Server is kicking us during login.
    fn handle_login_disconnect(&self, data: &mut Bytes) {
        match ClientboundLoginDisconnectPacket::deserialize(data) {
            Ok(pkt) => {
                let privacy_policy = Geyser::instance().privacy_policy();
                warn!("Login disconnect: {}", privacy_policy.detail(&pkt.reason));
                // Close the session
                let session = self.session.clone();
                tokio::spawn(async move {
                    session.close(&format!("Login failed: {}", pkt.reason)).await;
                });
            }
            Err(e) => warn!("Failed to decode LoginDisconnect packet: {}", e),
        }
    }

    /// Handle encryption request
    ///
    /// For online-mode servers, this requires encryption setup.
    /// For offline-mode servers (online-mode=false), this shouldn't be received.
    fn handle_encryption_request(&self, data: &mut Bytes) {
        match ClientboundLoginHelloPacket::deserialize(data) {
            Ok(pkt) => {
                if pkt.should_authenticate {
                    // Server wants encryption - we don't support this yet for offline proxy
                    warn!("Server requested encryption (online-mode=true). This is not supported for offline proxy.");
                    let session = self.session.clone();
                    tokio::spawn(async move {
                        session.close("Server requires online-mode authentication. Configure the Java server with online-mode=false or use Floodgate.").await;
                    });
                } else {
                    // should_authenticate=false means we don't need to authenticate
                    // This shouldn't normally happen - servers typically don't send HelloPacket
                    // if online-mode=false
                    debug!("Received encryption request with should_authenticate=false");
                }
            }
            Err(e) => warn!("Failed to decode LoginHello packet: {}", e),
        }
    }

    /// Handle login success
    ///
    /// Server confirms login is complete. We need to:
    /// 1. Send LoginAcknowledged
    /// 2. Transition to CONFIGURATION state
    ///
    /// Returns true to indicate login is complete.
    async fn handle_login_finished(&self, data: &mut Bytes) -> bool {
        tracing::debug!("[LOGIN] handle_login_finished called with {} bytes", data.len());
        match ClientboundLoginFinishedPacket::deserialize(data) {
            Ok(pkt) => {
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::LoginFinishedSeen,
                );
                let privacy_policy = Geyser::instance().privacy_policy();
                info!(
                    "Java login successful for player {} (UUID: {})",
                    privacy_policy.detail(&pkt.username),
                    privacy_policy.detail(&pkt.profile_id)
                );

                // Store the Java profile info in session
                // These will be used to identify the player on the Java server
                self.session.set_username(pkt.username.clone());
                self.session.set_uuid(pkt.profile_id);
                self.session.player_entity().base().set_uuid(pkt.profile_id);

                let geyser = Geyser::instance();
                geyser.session_manager().add_session(pkt.profile_id, self.session.clone());
                // The server has no skin for this player, so the others here get to see the one
                // they brought from Bedrock
                let offline = geyser.config().remote.auth_type == geyserite_api::AuthType::Offline;
                if offline || pkt.profile_id.as_u64_pair().0 == 0 {
                    if let Some(client_data) = self.session.client_data() {
                        crate::skin::manager::handle_bedrock_skin(pkt.profile_id, &client_data);
                    }
                }

                // Send LoginAcknowledged to server
                let ack = ServerboundLoginAcknowledgedPacket::new();
                let mut buf = BytesMut::new();
                ack.encode(&mut buf);

                // Login acknowledged is packet ID 3 in Login state
                let Some(registry) = MINECRAFT_CODEC.get_registry(ProtocolState::Login) else {
                    warn!("No Login state registry for sending LoginAcknowledged");
                    return false;
                };
                let ack_id = registry.get_serverbound_id::<ServerboundLoginAcknowledgedPacket>()
                    .unwrap_or(3); // Fallback to known ID

                debug!(
                    "[JAVA -> SERVER] Packet ID={} (0x{:02X}) Name=LoginAcknowledged State=Login DataLen={}",
                    ack_id, ack_id, buf.len()
                );

                let raw = RawPacket::new(ack_id, buf.freeze());

                // Send the packet using downstream session (captures packet if enabled)
                // Clone DownstreamSession from within read guard, then drop guard before awaiting
                let downstream_clone = {
                    let downstream_guard = self.session.downstream().read();
                    downstream_guard.as_ref().cloned()
                };

                if let Some(ds) = downstream_clone {
                    // Enqueue LoginAcknowledged, Configuration brand, and ClientInformation as
                    // one no-yield FIFO sequence. Do not place an await between these sends.
                    let locale = self.session.locale().to_lowercase();
                    let view_distance = self.session.client_render_distance() as i8;
                    if let Err(e) =
                        ds.send_login_finished_configuration(&raw, locale, view_distance)
                    {
                        crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                            crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::DownstreamSendFailed,
                        );
                        warn!("Failed to queue LoginFinished configuration packets: {:?}", e);
                        return false;
                    }

                    // The atomic state was set synchronously inside the enqueue sequence. Update
                    // JavaClient after all three packets have entered that same FIFO.
                    ds.set_state(ProtocolState::Configuration).await;
                    debug!("Transitioned to CONFIGURATION state");
                }

                // Not before the login is complete. Otherwise the answer could arrive before the
                // Java server is ready for it.
                if let Some(uploader) = geyser.skin_uploader() {
                    uploader.upload_skin(&self.session);
                }

                true // Login complete
            }
            Err(e) => {
                warn!("Failed to decode LoginFinished packet: {}", e);
                false
            }
        }
    }

    /// Handle compression setup
    ///
    /// Server wants to enable compression above a certain threshold.
    async fn handle_login_compression(&self, data: &mut Bytes) {
        match ClientboundLoginCompressionPacket::deserialize(data) {
            Ok(pkt) => {
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::LoginCompressionSeen,
                );
                tracing::debug!("[LOGIN] Decoded LoginCompression: threshold={}", pkt.threshold);
                if pkt.threshold >= 0 {
                    tracing::debug!("[LOGIN] Enabling compression with threshold: {}", pkt.threshold);

                    // Get client Arc outside lock to avoid holding lock across await
                    let client_arc = {
                        let downstream_guard = self.session.downstream().read();
                        downstream_guard.as_ref().map(|d| d.client())
                    };

                    if let Some(client) = client_arc {
                        tracing::debug!("[LOGIN] Got client arc, acquiring lock...");
                        let mut client_lock = client.lock().await;
                        tracing::debug!("[LOGIN] Got client lock, calling enable_compression");
                        client_lock.enable_compression(pkt.threshold);
                        tracing::debug!("[LOGIN] Compression enabled!");
                    } else {
                        tracing::error!("[LOGIN] No client arc available!");
                    }
                } else {
                    tracing::debug!("[LOGIN] Threshold < 0, compression disabled");
                }
            }
            Err(e) => warn!("Failed to decode LoginCompression packet: {}", e),
        }
    }

    /// Handle custom query (mod loader login-phase plugin messages, e.g. Forge/Fabric).
    ///
    /// Ported from: org/geysermc/geyser/translator/protocol/java/JavaCustomQueryTranslator.java
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCustomQueryTranslator.java
    ///
    /// A vanilla client doesn't know any plugin messages in the Login state, so we don't know
    /// any either - we always respond with null data via `ServerboundCustomQueryAnswerPacket`.
    /// Note: Fabric Networking API v1 will not let the client log in without this response, so
    /// silently ignoring the query (rather than answering it) leaves such servers unable to
    /// complete login through Geyserite.
    fn handle_custom_query(&self, data: &mut Bytes) {
        match ClientboundCustomQueryPacket::deserialize(data) {
            Ok(pkt) => {
                debug!("Received custom query on channel: {} (id: {}), responding with null", pkt.channel, pkt.transaction_id);
                self.session.send_custom_query_answer(pkt.transaction_id, None);
            }
            Err(e) => warn!("Failed to decode CustomQuery packet: {}", e),
        }
    }
}
