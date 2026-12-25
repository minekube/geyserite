//! How a Bedrock client agrees on a compression and logs in
//!
//! Ported from: org/geysermc/geyser/network/UpstreamPacketHandler.java
//! Ported from: org/geysermc/geyser/util/LoginEncryptionUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/UpstreamPacketHandler.java

use std::net::SocketAddr;

use bedrock_protocol_rs::packet::{
    AuthPayload, AuthType, LoginPacket, NetworkSettingsPacket, PacketCompressionAlgorithm, PlayStatus, PlayStatusPacket,
    RequestNetworkSettingsPacket, ServerToClientHandshakePacket,
};
use geyserite_api::{DefineNetworkChannelsState, EventBus, SessionInitializeEvent};
use tracing::{debug, warn};

use super::api::define_network_channels;
use super::handler::{LoginState, PacketHandler, PacketResult};
use super::protocol::{all_supported_versions, is_supported, DEFAULT_BEDROCK_PROTOCOL};
use super::resource_packs::PackTransfer;
use crate::auth::{
    create_encryption_handshake, parse_auth_payload, parse_client_data, validate_full_token, validate_self_signed_token,
    verify_client_data_jwt, verify_jwt_chain, AuthChainData, ClientData,
};
use crate::config::GeyserConfig;
use crate::constants::GEYSER_DOWNLOAD_LOCATION;
use crate::geyser::Geyser;
use crate::privacy::{runtime_address, runtime_detail};
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::text::GeyserLocale;
use crate::util::version_check_utils::VersionCheckUtils;

const COMPRESSION_THRESHOLD: u16 = 512;
/// What zlib uses when nobody chooses a level
const DEFAULT_COMPRESSION_LEVEL: u32 = 6;

/// Why a login is refused
enum LoginError {
    /// Nobody vouches for the player
    InvalidAccount(String),
    /// The login can't be understood
    Broken(String),
    /// WaterdogPE has to say who the player is, and didn't
    NothingForwarded,
}

impl PacketHandler {
    /// The first packet of a client
    pub(super) async fn handle_request_network_settings(&mut self, packet: RequestNetworkSettingsPacket) -> PacketResult {
        let version = packet.protocol_version;
        // Also for a client that isn't supported, or it doesn't understand why it has to leave
        self.protocol_version = version;
        self.session.upstream().write().set_protocol_version(version);
        if !is_supported(version) {
            self.session.disconnect(&outdated_message(version));
            return PacketResult::Handled;
        }

        let level = Geyser::current_config().advanced.bedrock.compression_level;
        let settings = NetworkSettingsPacket {
            compression_threshold: COMPRESSION_THRESHOLD,
            compression_algorithm: PacketCompressionAlgorithm::ZLib,
            client_throttle_enabled: false,
            client_throttle_threshold: 0,
            client_throttle_scalar: 0.0,
            sctp_recovery_profile: Default::default(),
        };
        let level = u32::try_from(level).unwrap_or(DEFAULT_COMPRESSION_LEVEL);
        if let Err(error) = self.session.send_settings_and_enable_compression(&settings, level).await {
            debug!("Failed to send the network settings: {}", runtime_detail(&error));
            return PacketResult::Failed;
        }
        self.network_settings_requested = true;
        self.state = LoginState::WaitingForLogin;
        PacketResult::Handled
    }

    pub(super) async fn handle_login(&mut self, packet: LoginPacket) -> PacketResult {
        let session = self.session.clone();
        if Geyser::try_instance().is_some_and(|geyser| geyser.is_shutting_down()) {
            // Don't allow new players in if we're no longer operating
            session.disconnect(&GeyserLocale::get_locale_string_log("geyser.core.shutdown.kick.message"));
            return PacketResult::Handled;
        }
        if !self.network_settings_requested {
            session.disconnect(&GeyserLocale::get_locale_string_log_args(
                "geyser.network.outdated.client",
                &[&all_supported_versions()],
            ));
            return PacketResult::Handled;
        }
        if self.received_login {
            session.disconnect("Received duplicate login packet!");
            return PacketResult::Handled;
        }
        self.received_login = true;

        match self.log_in(packet).await {
            Ok(()) => {}
            Err(LoginError::InvalidAccount(error)) => {
                warn!("Refused a login from {}: {}", runtime_address(session.address()), runtime_detail(&error));
                session.disconnect(&GeyserLocale::get_locale_string_log("geyser.network.remote.invalid_xbox_account"));
                return PacketResult::Handled;
            }
            Err(LoginError::Broken(error)) => {
                warn!("Unable to complete login: {}", runtime_detail(&error));
                session.disconnect("disconnectionScreen.internalError.cantConnect");
                return PacketResult::Handled;
            }
            Err(LoginError::NothingForwarded) => {
                session.disconnect("Did not receive IP and xuid forwarded from the proxy!");
                return PacketResult::Handled;
            }
        }

        if let Some(geyser) = Geyser::try_instance() {
            let sessions = geyser.session_manager();
            let xuid = session.xuid().unwrap_or_default();
            if sessions.is_xuid_already_pending(&xuid) || sessions.session_by_xuid(&xuid).is_some() {
                session.disconnect(&GeyserLocale::get_locale_string_log_args(
                    "geyser.auth.already_loggedin",
                    &[&session.bedrock_username()],
                ));
                return PacketResult::Handled;
            }
            sessions.add_pending_session(session.clone());
            session.forget_player_who_left();

            // Fired here, as we now know the client data
            let mut event = SessionInitializeEvent::new(Box::new(SessionConnection::new(session.clone())));
            geyser.event_bus().fire(&mut event);
            define_network_channels(&session, DefineNetworkChannelsState::Initialized);
        }

        session.send_packet(&PlayStatusPacket { status: PlayStatus::LoginSuccess });

        let packs = PackTransfer::offer(&session);
        if session.is_closed() {
            // An extension sent the player away while it chose the packs
            return PacketResult::Handled;
        }
        self.packs = Some(packs);
        self.state = LoginState::WaitingForResourcePackResponse;
        GeyserLocale::load(&session.locale());
        PacketResult::Handled
    }

    /// Checks who the player is, and encrypts the connection from then on
    ///
    /// Ported from: `LoginEncryptionUtils.encryptConnectionWithCert`
    async fn log_in(&self, packet: LoginPacket) -> Result<(), LoginError> {
        let session = &self.session;
        let (chain, client_data) = check_login(session, &Geyser::current_config(), packet).await?;
        debug!(xbox_authenticated = chain.xbox_authed, "Bedrock player login accepted");
        let identity_key = chain.identity.identity_public_key.clone().unwrap_or_default();
        session.set_auth_chain_data(chain);
        session.set_client_data(client_data);

        // NetherNet encrypts everything itself, and was just bound to the key of this login
        if session.uses_bedrock_encryption() {
            let handshake = create_encryption_handshake(&identity_key).map_err(|error| LoginError::Broken(error.to_string()))?;
            session
                .send_handshake_and_enable_encryption(&ServerToClientHandshakePacket::new(handshake.jwt), handshake.encryption_key)
                .await
                .map_err(|error| LoginError::Broken(error.to_string()))?;
        }
        Ok(())
    }
}

/// Says which versions can join instead
///
/// Ported from: `UpstreamPacketHandler.setCorrectCodec`
fn outdated_message(client_version: i32) -> String {
    let supported = all_supported_versions();
    if client_version < DEFAULT_BEDROCK_PROTOCOL {
        return GeyserLocale::get_locale_string_log_args("geyser.network.outdated.client", &[&supported]);
    }
    // Too early to know the language of the player
    let mut message = GeyserLocale::get_locale_string_log_args("geyser.network.outdated.server", &[&supported]);
    if VersionCheckUtils::latest_bedrock_release() == Some(client_version) {
        // A longer message would be cut off on smaller screens
        message.push('\n');
        message += &GeyserLocale::get_locale_string_log_args("geyser.version.new.on_disconnect", &[GEYSER_DOWNLOAD_LOCATION]);
    }
    message
}

/// Checks everything the client tells about the player
async fn check_login(
    session: &GeyserSession,
    config: &GeyserConfig,
    packet: LoginPacket,
) -> Result<(AuthChainData, ClientData), LoginError> {
    let invalid = |error: &dyn std::fmt::Display| LoginError::InvalidAccount(error.to_string());
    let auth_type = packet.auth_payload.auth_type();
    // Guests are the additional players of a splitscreen
    if auth_type == AuthType::Guest {
        return Err(invalid(&"guests can't join"));
    }
    let signed_token = match &packet.auth_payload {
        AuthPayload::CertificateChain { .. } => None,
        AuthPayload::Token { token, auth_type: AuthType::SelfSigned } => {
            validate_self_signed_token(token).map_err(|error| invalid(&error))?;
            Some(false)
        }
        AuthPayload::Token { token, auth_type: AuthType::Full } => {
            validate_full_token(token).await.map_err(|error| invalid(&error))?;
            Some(true)
        }
        AuthPayload::Token { .. } => return Err(invalid(&"unsupported kind of login")),
    };

    let mut chain = parse_auth_payload(&packet.auth_payload, packet.client_data_jwt.clone())
        .map_err(|error| LoginError::Broken(error.to_string()))?;
    // A certificate chain is either signed by Mojang or, with a single certificate, by nobody.
    // Everything else is refused, whatever the config says.
    chain.xbox_authed = match signed_token {
        Some(signed) => signed,
        None => verify_jwt_chain(&chain.chain).map_err(|error| invalid(&error))?,
    };

    // The client data is signed with the key of the player. Without this check somebody could join
    // with the identity of one player and the skin and device of another.
    let identity_key = chain.identity.identity_public_key.clone().ok_or_else(|| invalid(&"there is no identity key"))?;
    verify_client_data_jwt(&chain.client_data_jwt, &identity_key).map_err(|error| invalid(&error))?;

    let client_data = parse_client_data(&chain.client_data_jwt).map_err(|error| LoginError::Broken(error.to_string()))?;
    if config.advanced.bedrock.use_waterdogpe_forwarding {
        // The proxy signs the login with its own key, so there is nothing to compare
        use_forwarded_identity(session, &mut chain, &client_data)?;
    } else {
        // The login has to come from whoever opened the transport, or a client could join as a
        // player whose login it got hold of. Always holds for RakNet, which knows no identities.
        session.verify_transport_identity(&identity_key).map_err(|error| invalid(&error))?;
    }
    if chain.identity.xuid.is_empty() || chain.identity.display_name.is_empty() {
        return Err(invalid(&"the player has no name or xuid"));
    }
    // What kind of login it says to be doesn't matter. A proxy that signs it again may leave that as it was.
    if !chain.xbox_authed && config.advanced.bedrock.validate_bedrock_login {
        return Err(invalid(&"the login isn't signed"));
    }
    Ok((chain, client_data))
}

/// Takes the address and the Xbox account that WaterdogPE put into the client data
fn use_forwarded_identity(
    session: &GeyserSession,
    chain: &mut AuthChainData,
    client_data: &ClientData,
) -> Result<(), LoginError> {
    let forwarded = client_data.waterdog.as_ref().ok_or(LoginError::NothingForwarded)?;
    chain.identity.xuid = forwarded.xuid.clone();
    session.upstream().write().set_address(SocketAddr::new(forwarded.ip, 0));
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    /// A login that only the client signed, or a proxy such as WaterdogPE
    fn unsigned_login(auth_type: AuthType) -> LoginPacket {
        use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
        use base64::engine::Engine;
        use p384::ecdsa::{signature::Signer, Signature, SigningKey};
        use p384::pkcs8::EncodePublicKey;
        use serde_json::{json, Value};

        let key = SigningKey::random(&mut rand::rngs::OsRng);
        let public_key = STANDARD.encode(key.verifying_key().to_public_key_der().unwrap().as_bytes());
        let sign = |claims: Value| {
            let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
            let signed = format!("{}.{}", part(&json!({ "alg": "ES384", "x5u": public_key })), part(&claims));
            let signature: Signature = key.sign(signed.as_bytes());
            format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
        };
        let player = json!({
            "XUID": "2535",
            "displayName": "Alex",
            "identity": "00000000-0000-0000-0000-000000000001",
        });
        LoginPacket {
            protocol_version: DEFAULT_BEDROCK_PROTOCOL,
            auth_payload: AuthPayload::CertificateChain {
                chain: vec![sign(json!({ "extraData": player, "identityPublicKey": public_key }))],
                auth_type,
            },
            client_data_jwt: sign(json!({})),
        }
    }

    #[tokio::test]
    async fn a_login_only_has_to_be_signed_while_logins_are_validated() {
        let session = GeyserSession::for_test().await;
        let mut config = GeyserConfig::default();
        for (validated, auth_type) in
            [(true, AuthType::Full), (true, AuthType::SelfSigned), (false, AuthType::Full), (false, AuthType::SelfSigned)]
        {
            config.advanced.bedrock.validate_bedrock_login = validated;
            let checked = check_login(&session, &config, unsigned_login(auth_type)).await;
            match checked {
                Ok((chain, _)) => assert_eq!((validated, chain.identity.xuid.as_str()), (false, "2535")),
                Err(LoginError::InvalidAccount(error)) => {
                    assert_eq!((validated, error.as_str()), (true, "the login isn't signed"), "{auth_type:?}");
                }
                Err(_) => panic!("it can be read"),
            }
        }
    }

    async fn handler() -> PacketHandler {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        PacketHandler::new(session)
    }

    #[tokio::test]
    async fn an_old_client_is_told_which_versions_can_join() {
        let mut handler = handler().await;
        handler.handle_request_network_settings(RequestNetworkSettingsPacket { protocol_version: 291 }).await;
        assert!(handler.session.is_closed());
        assert_eq!(handler.session.protocol_version(), 291);
        assert_eq!(handler.state(), LoginState::WaitingForNetworkSettings);
    }

    #[test]
    fn the_message_tells_who_has_to_update() {
        GeyserLocale::load("en_US").unwrap();
        assert!(outdated_message(DEFAULT_BEDROCK_PROTOCOL - 1).starts_with("Outdated Bedrock client! "));
        assert!(outdated_message(DEFAULT_BEDROCK_PROTOCOL + 1).starts_with("Outdated Geyser proxy! "));
    }

    #[tokio::test]
    async fn waterdog_says_who_the_player_is() {
        use base64::engine::{general_purpose::URL_SAFE_NO_PAD, Engine};

        let session = GeyserSession::for_test().await;
        let proxy = session.address();
        let client_data = |payload: &str| {
            let jwt = format!("{}.{}.", URL_SAFE_NO_PAD.encode("{}"), URL_SAFE_NO_PAD.encode(payload));
            parse_client_data(&jwt).unwrap()
        };
        let mut chain = AuthChainData {
            payload_kind: crate::auth::AuthPayloadKind::CertificateChain,
            identity: Default::default(),
            xbox_authed: false,
            chain: Vec::new(),
            token: None,
            client_data_jwt: String::new(),
        };

        let missing = use_forwarded_identity(&session, &mut chain, &client_data("{}"));
        assert!(matches!(missing, Err(LoginError::NothingForwarded)));
        assert_eq!((session.address(), chain.identity.xuid.as_str()), (proxy, ""));

        let forwarded = client_data(r#"{"Waterdog_IP":"192.0.2.7","Waterdog_XUID":"2535"}"#);
        assert!(use_forwarded_identity(&session, &mut chain, &forwarded).is_ok());
        assert_eq!((session.address().ip().to_string().as_str(), chain.identity.xuid.as_str()), ("192.0.2.7", "2535"));
    }
}
