//! Java Login state packet handler
//!
//! Handles packets received during the Login protocol state.
//! This state occurs after the handshake and before the configuration state.
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/ClientListener.java (login handling)
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/ClientListener.java
//!
//! The login flow:
//! 1. Client sends Handshake (intent=LOGIN) and Hello (username, UUID)
//! 2. Server may announce encryption (Key) and compression (SetupCompression)
//! 3. Server may start them with ApplyOptions, which the client answers with OptionsApplied
//! 4. Server sends LoginFinished, which may start them as well
//! 5. Client sends LoginAcknowledged and both sides transition to CONFIGURATION state

use std::sync::Arc;

use bytes::Bytes;
use tracing::{debug, info, warn};

use geyserite_api::AuthType;
use geyserite_protocol_java::client_login::{ClientLogin, SettingsAnswer};
use geyserite_protocol_java::codec::PacketCodec;
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::login::{
    ClientboundApplyOptionsPacket, ClientboundCustomQueryPacket, ClientboundKeyPacket,
    ClientboundLoginDisconnectPacket, ClientboundLoginFinishedPacket, ClientboundSetupCompressionPacket,
};
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use geyserite_protocol_java::JavaProtocolError;

use crate::auth::{JavaAccount, SessionService};
use crate::geyser::Geyser;
use crate::session::GeyserSession;
use crate::text::{GeyserLocale, MinecraftLocale};

type Result<T> = std::result::Result<T, JavaProtocolError>;

/// Handler for Java Login state packets
///
/// Based on MCProtocolLib's ClientListener login handling.
pub struct JavaLoginHandler {
    session: Arc<GeyserSession>,
    login: ClientLogin,
    /// Needed for servers that check the accounts of their players
    account: Option<JavaAccount>,
    session_service: SessionService,
}

impl JavaLoginHandler {
    /// `username` is the name that was sent to the server
    pub fn new(session: Arc<GeyserSession>, username: String, account: Option<JavaAccount>) -> Self {
        Self {
            session,
            login: ClientLogin::new(username),
            account,
            session_service: SessionService::default(),
        }
    }

    /// Handle an incoming Login state packet. `codec` reads the packets of the server.
    ///
    /// Returns true if login is complete and we should transition to CONFIGURATION. A server that
    /// breaks the protocol can't be used any longer, so the session is closed then.
    pub async fn handle_packet(&mut self, id: i32, data: Bytes, codec: &mut PacketCodec) -> bool {
        match self.handle(id, data, codec).await {
            Ok(complete) => complete,
            Err(error) => {
                warn!("Java login failed: {}", crate::privacy::runtime_detail(&error));
                self.session.close(&format!("Login failed: {error}")).await;
                false
            }
        }
    }

    async fn handle(&mut self, id: i32, mut data: Bytes, codec: &mut PacketCodec) -> Result<bool> {
        let data = &mut data;
        if let Some(packet) = read::<ClientboundLoginDisconnectPacket>(id, data)? {
            self.handle_login_disconnect(packet).await;
        } else if let Some(packet) = read::<ClientboundKeyPacket>(id, data)? {
            self.handle_key(packet).await?;
        } else if let Some(packet) = read::<ClientboundSetupCompressionPacket>(id, data)? {
            crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::LoginCompressionSeen,
            );
            self.login.setup_compression(packet.threshold);
        } else if let Some(packet) = read::<ClientboundApplyOptionsPacket>(id, data)? {
            let SettingsAnswer { packet, settings } = self.login.apply_options(packet.options)?;
            self.send(&packet)?;
            codec.apply(&settings);
        } else if let Some(packet) = read::<ClientboundLoginFinishedPacket>(id, data)? {
            let SettingsAnswer { packet: answer, settings } = self.login.finished(packet.options)?;
            self.handle_login_finished(packet, answer).await?;
            codec.apply(&settings);
            return Ok(true);
        } else if let Some(packet) = read::<ClientboundCustomQueryPacket>(id, data)? {
            self.handle_custom_query(packet);
        } else {
            debug!("Unhandled Login packet ID: 0x{:02X}", id);
        }
        Ok(false)
    }

    fn send(&self, packet: &RawPacket) -> Result<()> {
        let downstream = self.session.downstream().read().clone();
        downstream.ok_or(JavaProtocolError::ConnectionClosed)?.send_packet(packet)
    }

    /// Server is kicking us during login.
    async fn handle_login_disconnect(&self, pkt: ClientboundLoginDisconnectPacket) {
        let privacy_policy = Geyser::instance().privacy_policy();
        warn!("Login disconnect: {}", privacy_policy.detail(&pkt.reason));
        self.session.close(&format!("Login failed: {}", pkt.reason)).await;
    }

    /// The server wants an encrypted connection, and maybe to know that the player owns the account
    async fn handle_key(&mut self, packet: ClientboundKeyPacket) -> Result<()> {
        if packet.should_authenticate && self.account.is_none() {
            self.unexpected_encryption().await;
            return Ok(());
        }
        let answer = self.login.key(packet)?;
        if let (Some(server_id), Some(account)) = (answer.session_server_id, &self.account) {
            if let Err(error) = self.session_service.join_server(account, &server_id).await {
                warn!("Could not reach the session server: {error}");
                let text = MinecraftLocale::get_locale_string("disconnect.loginFailedInfo", &self.session.locale());
                self.session.close(&text.replace("%s", &error.to_string())).await;
                return Ok(());
            }
        }
        self.send(&answer.packet)
    }

    /// Ported from: `GeyserSessionAdapter.disconnected` with an `UnexpectedEncryptionException`
    async fn unexpected_encryption(&self) {
        let key = if Geyser::instance().config().remote.auth_type == AuthType::Floodgate {
            // Likely that Floodgate is not configured correctly.
            warn!("{}", GeyserLocale::get_locale_string_log("geyser.network.remote.floodgate_login_error_standalone"));
            "geyser.network.remote.floodgate_login_error"
        } else {
            // Explain that they may be looking for Floodgate.
            warn!("{}", GeyserLocale::get_locale_string_log_args(
                "geyser.network.remote.floodgate_explanation_standalone",
                &[crate::constants::FLOODGATE_DOWNLOAD_LOCATION],
            ));
            // Server expects online mode
            "geyser.network.remote.authentication_type_mismatch"
        };
        self.session.close(&GeyserLocale::get_player_locale_string(key, &self.session.locale(), &[])).await;
    }

    /// Server confirms login is complete. Answers it and goes on to the CONFIGURATION state.
    async fn handle_login_finished(&self, pkt: ClientboundLoginFinishedPacket, answer: RawPacket) -> Result<()> {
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

        let downstream = self.session.downstream().read().clone();
        if let Some(ds) = downstream {
            // Enqueue LoginAcknowledged, Configuration brand, and ClientInformation as
            // one no-yield FIFO sequence. Do not place an await between these sends.
            let locale = self.session.locale().to_lowercase();
            let view_distance = self.session.client_render_distance() as i8;
            ds.send_login_finished_configuration(&answer, locale, view_distance).inspect_err(|_| {
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::DownstreamSendFailed,
                );
            })?;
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
        Ok(())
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
    fn handle_custom_query(&self, pkt: ClientboundCustomQueryPacket) {
        debug!("Received custom query on channel: {} (id: {}), responding with null", pkt.channel, pkt.transaction_id);
        self.session.send_custom_query_answer(pkt.transaction_id, None);
    }
}

/// The packet if the id is the one of this type
fn read<T: MinecraftPacket>(id: i32, data: &mut Bytes) -> Result<Option<T>> {
    let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Login);
    if registry.and_then(|it| it.get_clientbound_id::<T>()) != Some(id) {
        return Ok(None);
    }
    T::deserialize(data).map(Some)
}

#[cfg(test)]
mod tests {
    use bytes::{BufMut, BytesMut};
    use tokio::sync::mpsc::UnboundedReceiver;
    use uuid::Uuid;

    use geyserite_protocol_java::packets::login::ConnectionOptions;

    use super::*;
    use crate::auth::session_service::tests::{account, session_server};
    use crate::network::downstream::login_finished_order_tests::queued_downstream;

    const BOTH: ConnectionOptions =
        ConnectionOptions(ConnectionOptions::ENCRYPTION | ConnectionOptions::COMPRESSION);

    /// The handler of a player who is called Steve, and what he sends to the server
    async fn login(account: Option<JavaAccount>) -> (JavaLoginHandler, UnboundedReceiver<RawPacket>) {
        Geyser::init(crate::config::GeyserConfig::default(), None);
        let session = Arc::new(GeyserSession::for_test().await);
        let (downstream, sent) = queued_downstream();
        downstream.set_state_sync(ProtocolState::Login);
        session.set_downstream(downstream);
        (JavaLoginHandler::new(session, "Steve".to_string(), account), sent)
    }

    async fn receive<T: MinecraftPacket>(handler: &mut JavaLoginHandler, codec: &mut PacketCodec, packet: T) -> bool {
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Login).unwrap();
        let mut data = BytesMut::new();
        packet.serialize(&mut data);
        handler.handle_packet(registry.get_clientbound_id::<T>().unwrap(), data.freeze(), codec).await
    }

    fn key(should_authenticate: bool) -> ClientboundKeyPacket {
        ClientboundKeyPacket { salt: 5, server_id: String::new(), public_key: [9; 32], should_authenticate }
    }

    fn finished(options: ConnectionOptions) -> ClientboundLoginFinishedPacket {
        let (id, session) = (Uuid::from_u128(7), Uuid::from_u128(8));
        ClientboundLoginFinishedPacket::new(id, "Steve".to_string(), Vec::new(), session, options)
    }

    fn ids(sent: &mut UnboundedReceiver<RawPacket>) -> Vec<(i32, bool)> {
        std::iter::from_fn(|| sent.try_recv().ok())
            .map(|packet| (packet.id, packet.settings_after().is_some_and(|it| it.encryption.is_some())))
            .collect()
    }

    #[tokio::test]
    async fn the_connection_changes_right_after_the_answer() {
        // With the last packet of the login, or with one before it
        for early in [false, true] {
            let (mut handler, mut sent) = login(None).await;
            let mut codec = PacketCodec::new();
            assert!(!receive(&mut handler, &mut codec, key(false)).await);
            assert!(!receive(&mut handler, &mut codec, ClientboundSetupCompressionPacket { threshold: 64 }).await);
            assert_eq!(ids(&mut sent), [(1, false)]);
            assert!(!codec.is_encryption_enabled() && !codec.is_compression_enabled());

            if early {
                assert!(!receive(&mut handler, &mut codec, ClientboundApplyOptionsPacket { options: BOTH }).await);
                assert_eq!(ids(&mut sent), [(5, true)]);
                assert!(codec.is_encryption_enabled());
            }
            let options = if early { ConnectionOptions::default() } else { BOTH };
            assert!(receive(&mut handler, &mut codec, finished(options)).await);
            // LoginAcknowledged, then the brand and the settings of the client
            assert_eq!(ids(&mut sent), [(3, !early), (2, false), (0, false)]);
            assert!(codec.is_encryption_enabled());
            assert_eq!(codec.compression_threshold(), 64);
            assert_eq!(handler.session.player_entity().base().uuid(), Uuid::from_u128(7));
            assert!(!handler.session.is_closed());
        }
    }

    #[tokio::test]
    async fn servers_that_check_accounts_need_one() {
        let (mut handler, mut sent) = login(None).await;
        assert!(!receive(&mut handler, &mut PacketCodec::new(), key(true)).await);
        assert!(handler.session.is_closed() && ids(&mut sent).is_empty());

        let (mut handler, mut sent) = login(Some(account())).await;
        let (service, request) = session_server("204 No Content").await;
        handler.session_service = service;
        assert!(!receive(&mut handler, &mut PacketCodec::new(), key(true)).await);
        let (_, body) = request.await.unwrap();
        assert_eq!(body["selectedProfile"], account().profile_id.simple().to_string());
        assert!(!body["serverId"].as_str().unwrap().is_empty());
        assert!(!handler.session.is_closed());
        assert_eq!(ids(&mut sent), [(1, false)]);
    }

    #[tokio::test]
    async fn broken_logins_close_the_session() {
        let (mut handler, _sent) = login(None).await;
        // Encryption without a key
        assert!(!receive(&mut handler, &mut PacketCodec::new(), ClientboundApplyOptionsPacket { options: BOTH }).await);
        assert!(handler.session.is_closed());

        let (mut handler, _sent) = login(None).await;
        let mut data = BytesMut::new();
        data.put_u8(1);
        assert!(!handler.handle_packet(1, data.freeze(), &mut PacketCodec::new()).await);
        assert!(handler.session.is_closed());
    }
}
