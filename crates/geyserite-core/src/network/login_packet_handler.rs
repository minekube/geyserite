//! How a Bedrock client agrees on a compression and logs in. Every packet but the next one of this
//! sequence ends the connection.
//!
//! Ported from: org/geysermc/geyser/network/bedrock/LoginPacketHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/LoginPacketHandler.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    ClientToServerHandshakePacket, LoginPacket, NetworkSettingsPacket, PacketCompressionAlgorithm, PlayStatus,
    PlayStatusPacket, RequestNetworkSettingsPacket, ServerToClientHandshakePacket, VersionedPacket,
};
use bedrock_protocol_rs::types::ProtocolResult;
use bytes::Bytes;
use geyserite_api::{DefineNetworkChannelsState, EventBus, SessionInitializeEvent};
use tracing::{debug, info, warn};

use super::api::define_network_channels;
use super::handler::{log_client_packet, log_packet_decode_failure, packet_name, PacketHandler, PacketResult};
use super::login_identity::{check_login, LoginError, LoginIdentity};
use super::protocol::{all_supported_versions, is_supported, DEFAULT_BEDROCK_PROTOCOL};
use crate::auth::create_encryption_handshake;
use crate::constants::{GEYSERITE_DOWNLOAD_LOCATION, NAME};
use crate::geyser::Geyser;
use crate::privacy::{runtime_address, runtime_detail};
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::telemetry::{EndReason, LoginStep};
use crate::text::GeyserLocale;
use crate::util::version_check_utils::VersionCheckUtils;

const COMPRESSION_THRESHOLD: u16 = 512;
/// What zlib uses when nobody chooses a level
const DEFAULT_COMPRESSION_LEVEL: u32 = 6;

/// What the client has to send next
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    NetworkSettings,
    Login,
    /// Counts only if it was encrypted
    Handshake,
    /// Nothing, the login is over
    Done,
}

impl Stage {
    fn expected_packet(self) -> Option<u32> {
        match self {
            Self::NetworkSettings => Some(RequestNetworkSettingsPacket::packet_id()),
            Self::Login => Some(LoginPacket::packet_id()),
            Self::Handshake => Some(ClientToServerHandshakePacket::packet_id()),
            Self::Done => None,
        }
    }
}

pub(super) struct LoginPacketHandler {
    session: Arc<GeyserSession>,
    stage: Stage,
}

impl LoginPacketHandler {
    pub(super) fn new(session: Arc<GeyserSession>) -> Self {
        Self { session, stage: Stage::NetworkSettings }
    }

    /// Returns who handles the packets of the client from now on, once it logged in
    pub(super) async fn handle_packet(&mut self, id: u32, data: Bytes) -> Result<Option<PacketHandler>, PacketResult> {
        let session = self.session.clone();
        if session.is_closed() {
            // The rest of the batch that sent the client away
            return Ok(None);
        }
        let expected = self.stage.expected_packet() == Some(id)
            && (self.stage != Stage::Handshake || session.upstream().read().connection().has_received_encrypted());
        if !expected {
            debug!("Disconnecting on packet {id} in the login stage {:?}", self.stage);
            session.telemetry().ends_because(EndReason::ClientError);
            session.disconnect("Invalid packet received!");
            return Ok(None);
        }

        let Some((id, data)) = session.bedrock_packet_received(id, data) else { return Ok(None) };
        log_client_packet(&session, id, &data, &format!("{:?}", self.stage));
        let len = data.len();
        self.read_packet(id, data).await.unwrap_or_else(|_| {
            log_packet_decode_failure(packet_name(id), session.protocol_version(), len);
            Err(PacketResult::Failed)
        })
    }

    async fn read_packet(
        &mut self,
        id: u32,
        mut data: Bytes,
    ) -> ProtocolResult<Result<Option<PacketHandler>, PacketResult>> {
        let version = self.session.protocol_version();
        Ok(match self.stage {
            // An extension put another packet in its place
            _ if self.stage.expected_packet() != Some(id) => Ok(None),
            Stage::NetworkSettings => {
                let packet = RequestNetworkSettingsPacket::deserialize(&mut data, version)?;
                self.handle_request_network_settings(packet).await.map(|()| None)
            }
            Stage::Login => {
                let packet = LoginPacket::deserialize(&mut data, version)?;
                // As large as what was read from it
                drop(data);
                Ok(self.handle_login(packet).await)
            }
            Stage::Handshake => {
                ClientToServerHandshakePacket::deserialize(&mut data, version)?;
                self.stage = Stage::Done;
                Ok(self.finish_login())
            }
            Stage::Done => Ok(None),
        })
    }

    pub(super) async fn handle_request_network_settings(
        &mut self,
        packet: RequestNetworkSettingsPacket,
    ) -> Result<(), PacketResult> {
        let version = packet.protocol_version;
        // Also for a client that isn't supported, or it doesn't understand why it has to leave
        self.session.upstream().write().set_protocol_version(version);
        if !is_supported(version) {
            self.session.telemetry().ends_because(EndReason::UnsupportedVersion);
            self.session.disconnect(&outdated_message(version, VersionCheckUtils::latest_bedrock_release()));
            return Ok(());
        }

        let settings = NetworkSettingsPacket {
            compression_threshold: COMPRESSION_THRESHOLD,
            compression_algorithm: PacketCompressionAlgorithm::ZLib,
            client_throttle_enabled: false,
            client_throttle_threshold: 0,
            client_throttle_scalar: 0.0,
            sctp_recovery_profile: Default::default(),
        };
        let level = Geyser::current_config().advanced.bedrock.compression_level;
        let level = u32::try_from(level).unwrap_or(DEFAULT_COMPRESSION_LEVEL);
        if let Err(error) = self.session.send_settings_and_enable_compression(&settings, level).await {
            debug!("Failed to send the network settings: {}", runtime_detail(&error));
            return Err(PacketResult::Failed);
        }
        self.stage = Stage::Login;
        Ok(())
    }

    pub(super) async fn handle_login(&mut self, packet: LoginPacket) -> Option<PacketHandler> {
        let session = self.session.clone();
        if Geyser::try_instance().is_some_and(Geyser::is_shutting_down) {
            // Don't allow new players in if we're no longer operating
            session.telemetry().ends_because(EndReason::Shutdown);
            session.disconnect(&GeyserLocale::get_locale_string_log("geyser.core.shutdown.kick.message"));
            return None;
        }
        self.stage = Stage::Done;
        let result = match check_login(&session, &Geyser::current_config(), packet).await {
            Ok(login) => self.start_session(login).await,
            Err(error) => Err(error),
        };
        match result {
            Ok(handler) => handler,
            Err(LoginError::InvalidAccount(error)) => {
                info!("Refused a login from {}: {}", runtime_address(session.address()), runtime_detail(&error));
                session.telemetry().ends_because(EndReason::InvalidAccount);
                session.disconnect(&GeyserLocale::get_locale_string_log("geyser.network.remote.invalid_xbox_account"));
                None
            }
            Err(LoginError::Broken(error)) => {
                warn!("Unable to complete login: {}", runtime_detail(&error));
                session.telemetry().ends_because(EndReason::InternalError);
                session.disconnect("disconnectionScreen.internalError.cantConnect");
                None
            }
            Err(LoginError::NothingForwarded) => {
                session.telemetry().ends_because(EndReason::AuthenticationFailed);
                session.disconnect("Did not receive IP and xuid forwarded from the proxy!");
                None
            }
        }
    }

    /// Encrypts the connection. The login counts once the client shows that it can read what comes
    /// then, because somebody who only got hold of the login of a player can't.
    async fn start_session(&mut self, login: LoginIdentity) -> Result<Option<PacketHandler>, LoginError> {
        let session = &self.session;
        let LoginIdentity { mut chain, client_data, public_key } = login;
        if Geyser::try_instance().is_none_or(|geyser| geyser.skin_uploader().is_none()) {
            // It is as large as the skin, and nobody else needs it
            chain.client_data_jwt = String::new();
        }
        debug!(xbox_authenticated = chain.xbox_authed, "Bedrock player login accepted");
        session.upstream().write().update_codec(&client_data.game_version);
        session.set_auth_chain_data(chain);
        session.set_client_data(client_data);

        if !session.uses_bedrock_encryption() {
            // The transport already bound the login to the client's key
            return Ok(self.finish_login());
        }
        let broken = |error: &dyn std::fmt::Display| LoginError::Broken(error.to_string());
        let handshake = create_encryption_handshake(&public_key).map_err(|error| broken(&error))?;
        session
            .send_handshake_and_enable_encryption(
                &ServerToClientHandshakePacket::new(handshake.jwt),
                handshake.encryption_key,
            )
            .await
            .map_err(|error| broken(&error))?;
        self.stage = Stage::Handshake;
        Ok(None)
    }

    fn finish_login(&self) -> Option<PacketHandler> {
        let session = &self.session;
        if let Some(geyser) = Geyser::try_instance() {
            let sessions = geyser.session_manager();
            let xuid = session.xuid().unwrap_or_default();
            if sessions.is_xuid_already_pending(&xuid) || sessions.session_by_xuid(&xuid).is_some() {
                session.telemetry().ends_because(EndReason::AlreadyLoggedIn);
                session.disconnect(&GeyserLocale::get_locale_string_log_args(
                    "geyser.auth.already_loggedin",
                    &[&session.bedrock_username()],
                ));
                return None;
            }
            sessions.add_pending_session(session.clone());
            session.forget_player_who_left();

            // Fired here, as we now know the client data
            let mut event = SessionInitializeEvent::new(Box::new(SessionConnection::new(session.clone())));
            geyser.event_bus().fire(&mut event);
            define_network_channels(session, DefineNetworkChannelsState::Initialized);
        }

        session.send_packet(&PlayStatusPacket { status: PlayStatus::LoginSuccess });
        session.telemetry().reached(LoginStep::BedrockHandshake);
        Some(PacketHandler::new(session.clone()))
    }
}

/// Says which versions can join instead
///
/// Ported from: `LoginPacketHandler.setCorrectCodec`
fn outdated_message(client_version: i32, latest_release: Option<i32>) -> String {
    let supported = all_supported_versions();
    if client_version < DEFAULT_BEDROCK_PROTOCOL {
        return GeyserLocale::get_locale_string_log_args("geyser.network.outdated.client", &[&supported]);
    }
    // Too early to know the language of the player
    let mut message = GeyserLocale::get_locale_string_log_args("geyser.network.outdated.server", &[&supported]);
    if latest_release == Some(client_version) {
        // A longer message would be cut off on smaller screens. Not the text of Java, which says that the latest
        // Geyser supports this version: Geyserite may follow later
        message += &format!("\n§aA server admin can look for a newer {NAME} at §9{GEYSERITE_DOWNLOAD_LOCATION}");
    }
    message
}

/// Ported from: org/geysermc/geyser/network/bedrock/LoginPacketHandlerTest.java
#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{ClientCacheStatusPacket, DisconnectPacket, ResourcePacksInfoPacket};
    use bedrock_protocol_rs::Connection;

    use super::super::login_identity::tests::login;
    use super::*;

    const COMMAND_REQUEST: u32 = 77;
    const LOADING_SCREEN: u32 = 312;

    /// A client that sends the packets of a login
    struct Client {
        session: Arc<GeyserSession>,
        handler: LoginPacketHandler,
        joined: bool,
    }

    impl Client {
        async fn new(encrypted: bool) -> Self {
            let connection = if encrypted { Connection::for_test().await } else { Connection::for_nethernet_test("") };
            let session = GeyserSession::shared_for_test_on(connection);
            Self { handler: LoginPacketHandler::new(session.clone()), session, joined: false }
        }

        async fn send(&mut self, id: u32, data: Bytes) {
            self.joined |= self.handler.handle_packet(id, data).await.unwrap().is_some();
        }

        async fn send_packet<P: VersionedPacket>(&mut self, packet: P) {
            let mut data = bytes::BytesMut::new();
            packet.serialize(&mut data, DEFAULT_BEDROCK_PROTOCOL).unwrap();
            self.send(P::packet_id(), data.freeze()).await;
        }

        async fn request_network_settings(&mut self) {
            self.send_packet(RequestNetworkSettingsPacket { protocol_version: DEFAULT_BEDROCK_PROTOCOL }).await;
        }

        /// Only real accounts could send a packet for it
        async fn log_in(&mut self) {
            self.log_in_as(login()).await;
        }

        async fn log_in_as(&mut self, login: LoginIdentity) {
            assert_eq!(self.handler.stage, Stage::Login);
            self.handler.stage = Stage::Done;
            let handler = self.handler.start_session(login).await.ok().unwrap();
            self.joined |= handler.is_some();
        }

        fn receive_encrypted(&self) {
            self.session.upstream().read().connection().mark_received_encrypted();
        }

        async fn assert_disconnected_by(mut self, id: u32) {
            self.send(id, Bytes::new()).await;
            // Nothing after it is handled, not even a proper login
            self.send(id, Bytes::new()).await;
            self.request_network_settings().await;
            self.receive_encrypted();
            self.send_packet(ClientToServerHandshakePacket {}).await;
            let kicks = self.session.take_sent::<DisconnectPacket>();
            assert_eq!(kicks.len(), 1, "{id}");
            assert_eq!(kicks[0].kick_message, "Invalid packet received!", "{id}");
            assert!(!self.joined, "{id}");
        }

        fn assert_joined(self) {
            assert!(self.joined);
            assert!(!self.session.is_closed());
            assert_eq!(self.session.take_sent::<PlayStatusPacket>().len(), 1);
            assert_eq!(self.session.take_sent::<ResourcePacksInfoPacket>().len(), 1);
        }
    }

    #[tokio::test]
    async fn the_proper_sequence_logs_in() {
        let mut client = Client::new(true).await;
        client.request_network_settings().await;
        client.log_in().await;
        assert!(client.session.take_sent::<PlayStatusPacket>().is_empty());
        client.receive_encrypted();
        client.send_packet(ClientToServerHandshakePacket {}).await;
        client.assert_joined();
    }

    #[tokio::test]
    async fn who_leaves_during_the_login_is_not_kept() {
        Geyser::init(Default::default(), None);
        for leaves in [false, true] {
            let client = Client::new(true).await;
            // Nobody can join twice, not even in tests
            let xuid = rand::random::<u64>().to_string();
            let mut chain = login().chain;
            chain.identity.xuid = xuid.clone();
            client.session.set_auth_chain_data(chain);
            if leaves {
                // The task that reads from the client noticed it while the login was checked
                client.session.disconnect("Bye");
            }
            client.handler.finish_login();
            let sessions = Geyser::instance().session_manager();
            assert_eq!(sessions.is_xuid_already_pending(&xuid), !leaves);
            client.session.disconnect("Bye");
        }
    }

    #[tokio::test]
    async fn a_client_that_cannot_answer_does_not_take_the_place_of_the_player() {
        Geyser::init(Default::default(), None);
        let stolen = login();
        let xuid = stolen.chain.identity.xuid.clone();
        let mut thief = Client::new(true).await;
        thief.request_network_settings().await;
        thief.log_in_as(stolen).await;
        assert!(!thief.joined);
        assert!(thief.session.take_sent::<PlayStatusPacket>().is_empty());

        let mut login = login();
        login.chain.identity.xuid = xuid;
        let mut player = Client::new(true).await;
        player.request_network_settings().await;
        player.log_in_as(login).await;
        player.receive_encrypted();
        player.send_packet(ClientToServerHandshakePacket {}).await;
        player.assert_joined();
    }

    #[tokio::test]
    async fn a_login_without_encryption_is_done_right_away() {
        let mut client = Client::new(false).await;
        client.request_network_settings().await;
        client.log_in().await;
        client.assert_joined();
    }

    #[tokio::test]
    async fn only_the_request_for_network_settings_comes_first() {
        for id in
            [LoginPacket::packet_id(), ClientToServerHandshakePacket::packet_id(), COMMAND_REQUEST, LOADING_SCREEN]
        {
            Client::new(true).await.assert_disconnected_by(id).await;
        }
    }

    #[tokio::test]
    async fn only_a_login_follows_the_network_settings() {
        for id in
            [RequestNetworkSettingsPacket::packet_id(), ClientToServerHandshakePacket::packet_id(), COMMAND_REQUEST]
        {
            let mut client = Client::new(true).await;
            client.request_network_settings().await;
            client.assert_disconnected_by(id).await;
        }
    }

    #[tokio::test]
    async fn only_an_encrypted_handshake_follows_the_login() {
        let mut plaintext = Client::new(true).await;
        plaintext.request_network_settings().await;
        plaintext.log_in().await;
        plaintext.assert_disconnected_by(ClientToServerHandshakePacket::packet_id()).await;

        for id in [ClientCacheStatusPacket::packet_id(), LoginPacket::packet_id()] {
            let mut client = Client::new(true).await;
            client.request_network_settings().await;
            client.log_in().await;
            client.receive_encrypted();
            client.assert_disconnected_by(id).await;
        }
    }

    #[tokio::test]
    async fn an_old_client_is_told_which_versions_can_join() {
        let mut client = Client::new(true).await;
        client.send_packet(RequestNetworkSettingsPacket { protocol_version: 291 }).await;
        assert!(client.session.is_closed());
        assert_eq!(client.session.protocol_version(), 291);
        assert_eq!(client.handler.stage, Stage::NetworkSettings);
    }

    #[test]
    fn the_message_tells_who_has_to_update() {
        GeyserLocale::load("en_US").unwrap();
        let newer = DEFAULT_BEDROCK_PROTOCOL + 1;
        assert!(outdated_message(DEFAULT_BEDROCK_PROTOCOL - 1, Some(newer)).starts_with("Outdated Bedrock client! "));
        let unreleased = outdated_message(newer, None);
        assert!(unreleased.starts_with("Outdated Geyser proxy! "));
        assert_eq!(
            outdated_message(newer, Some(newer)),
            unreleased
                + "\n§aA server admin can look for a newer Geyserite at \
                   §9https://github.com/minekube/geyserite/releases/latest"
        );
    }
}
