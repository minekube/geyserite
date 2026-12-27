//! Checks who a player is that logs in
//!
//! Ported from: org/geysermc/geyser/util/LoginEncryptionUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/LoginEncryptionUtils.java

use std::fmt::Display;
use std::net::SocketAddr;

use bedrock_protocol_rs::packet::{AuthPayload, AuthType, LoginPacket};

use crate::auth::{
    parse_auth_payload, parse_client_data, validate_full_token, validate_self_signed_token, verify_client_data_jwt,
    verify_jwt_chain, AuthChainData, ClientData,
};
use crate::config::GeyserConfig;
use crate::session::GeyserSession;

/// Why a login is refused
#[derive(Debug, PartialEq, Eq)]
pub(super) enum LoginError {
    /// Nobody vouches for the player
    InvalidAccount(String),
    /// The login can't be understood, or its signatures are wrong
    Broken(String),
    /// WaterdogPE has to say who the player is, and didn't
    NothingForwarded,
}

fn invalid(error: impl Display) -> LoginError {
    LoginError::InvalidAccount(error.to_string())
}

fn broken(error: impl Display) -> LoginError {
    LoginError::Broken(error.to_string())
}

/// What a login that was accepted tells about the player
pub(super) struct LoginIdentity {
    pub chain: AuthChainData,
    pub client_data: ClientData,
    /// The key the player signed the login with
    pub public_key: String,
}

/// Checks everything the client tells about the player
///
/// Ported from: `LoginEncryptionUtils.encryptConnectionWithCert`
pub(super) async fn check_login(
    session: &GeyserSession,
    config: &GeyserConfig,
    packet: LoginPacket,
) -> Result<LoginIdentity, LoginError> {
    let config = &config.advanced.bedrock;
    // Guests are the additional players of a splitscreen
    if packet.auth_payload.auth_type() == AuthType::Guest {
        return Err(invalid("guests can't join"));
    }
    let chain = validate_payload(packet).await?;
    // What kind of login it says to be doesn't matter. A proxy that signs it again may leave that as it was.
    if !chain.xbox_authed && config.validate_bedrock_login {
        return Err(invalid("the login isn't signed"));
    }
    identify(session, chain, config.use_waterdogpe_forwarding)
}

/// Checks the signatures of the services that vouch for the player
async fn validate_payload(packet: LoginPacket) -> Result<AuthChainData, LoginError> {
    let signed_token = match &packet.auth_payload {
        AuthPayload::CertificateChain { .. } => None,
        AuthPayload::Token { token, auth_type: AuthType::SelfSigned } => {
            validate_self_signed_token(token).map_err(broken)?;
            Some(false)
        }
        AuthPayload::Token { token, auth_type: AuthType::Full } => {
            validate_full_token(token).await.map_err(broken)?;
            Some(true)
        }
        AuthPayload::Token { .. } => return Err(broken("unsupported kind of login")),
    };
    let mut chain = parse_auth_payload(&packet.auth_payload, packet.client_data_jwt).map_err(broken)?;
    // A certificate chain is either signed by Mojang or, with a single certificate, by nobody.
    // Everything else is refused, whatever the config says.
    chain.xbox_authed = match signed_token {
        Some(signed) => signed,
        None => verify_jwt_chain(&chain.chain).map_err(broken)?,
    };
    Ok(chain)
}

/// Checks that the rest of the login comes from the same player
fn identify(session: &GeyserSession, mut chain: AuthChainData, forwarded: bool) -> Result<LoginIdentity, LoginError> {
    // The client data is signed with the key of the player. Without this check somebody could join
    // with the identity of one player and the skin and device of another.
    let public_key = chain.identity.identity_public_key.clone().ok_or_else(|| broken("there is no identity key"))?;
    verify_client_data_jwt(&chain.client_data_jwt, &public_key).map_err(broken)?;
    let client_data = parse_client_data(&chain.client_data_jwt).map_err(broken)?;

    let connection = session.upstream().read().connection();
    if forwarded {
        // The proxy signs the login with its own key, so there is nothing to compare
        use_forwarded_identity(session, &mut chain, &client_data)?;
        connection.accept_forwarded_identity().map_err(invalid)?;
    } else {
        // The login has to come from whoever opened the transport, or a client could join as a
        // player whose login it got hold of. RakNet knows no identities, there the client has to
        // show that it can read what is encrypted for the player.
        connection.verify_transport_identity(&public_key).map_err(invalid)?;
    }
    // Stricter than Java on purpose: `LoginEncryptionUtils` has no such check, so with
    // `validate-bedrock-login: false` it lets a player in whose login has no XUID. Whether Geyserite
    // should do the same is still a question for the owner.
    if chain.identity.xuid.is_empty() || chain.identity.display_name.is_empty() {
        return Err(invalid("the player has no name or xuid"));
    }
    Ok(LoginIdentity { chain, client_data, public_key })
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

/// Ported from: org/geysermc/geyser/util/LoginIdentityBindingTest.java
#[cfg(test)]
pub(super) mod tests {
    use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
    use base64::Engine;
    use bedrock_protocol_rs::Connection;
    use p384::ecdsa::signature::Signer;
    use p384::ecdsa::{Signature, SigningKey};
    use p384::elliptic_curve::Generate;
    use p384::pkcs8::EncodePublicKey;
    use serde_json::{json, Value};

    use super::*;
    use crate::auth::{AuthPayloadKind, IdentityData};
    use crate::network::protocol::DEFAULT_BEDROCK_PROTOCOL;

    fn public_key(key: &SigningKey) -> String {
        STANDARD.encode(key.verifying_key().to_public_key_der().unwrap())
    }

    /// The login of a player as it is once the services are known to vouch for them. Only the
    /// signature of the client data is still open.
    fn signed_login(key: &SigningKey, signer: &SigningKey, client_data: &str) -> AuthChainData {
        let encode = |text: &str| URL_SAFE_NO_PAD.encode(text);
        let content = format!("{}.{}", encode(r#"{"alg":"ES384"}"#), encode(client_data));
        let signature: Signature = signer.sign(content.as_bytes());
        AuthChainData {
            payload_kind: AuthPayloadKind::CertificateChain,
            identity: IdentityData {
                // Nobody can join twice, not even in tests
                xuid: rand::random::<u64>().to_string(),
                display_name: "Fixture".to_owned(),
                identity_public_key: Some(public_key(key)),
                ..Default::default()
            },
            xbox_authed: true,
            chain: Vec::new(),
            token: None,
            client_data_jwt: format!("{content}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes())),
        }
    }

    /// A login that was accepted
    pub(in crate::network) fn login() -> LoginIdentity {
        let key = SigningKey::generate();
        let chain = signed_login(&key, &key, r#"{"GameVersion":"1.26.70"}"#);
        let client_data = parse_client_data(&chain.client_data_jwt).unwrap();
        LoginIdentity { chain, client_data, public_key: public_key(&key) }
    }

    /// Logs in on a transport that was opened with `admitted`
    fn log_in(
        admitted: &SigningKey,
        chain: AuthChainData,
        forwarded: bool,
    ) -> (Option<LoginError>, GeyserSession, bool) {
        let session = GeyserSession::on_connection_for_test(Connection::for_nethernet_test(&public_key(admitted)));
        let refused = identify(&session, chain, forwarded).err();
        let pending = session.upstream().read().connection().is_login_pending();
        (refused, session, pending)
    }

    const FORWARDED: &str = r#"{"GameVersion":"26.30","Waterdog_IP":"192.0.2.7","Waterdog_XUID":"2535412345678901"}"#;

    #[tokio::test]
    async fn the_login_has_to_be_of_the_player_who_opened_the_transport() {
        let (player, other) = (SigningKey::generate(), SigningKey::generate());
        let (refused, _, pending) = log_in(&player, signed_login(&player, &player, "{}"), false);
        assert_eq!((refused, pending), (None, false));
        let (refused, _, pending) = log_in(&player, signed_login(&other, &other, "{}"), false);
        assert!(matches!(refused, Some(LoginError::InvalidAccount(_))), "{refused:?}");
        assert!(!pending);
    }

    #[tokio::test]
    async fn a_proxy_vouches_for_its_players_only_with_their_account() {
        let (player, proxy) = (SigningKey::generate(), SigningKey::generate());
        let (refused, session, pending) = log_in(&player, signed_login(&proxy, &proxy, FORWARDED), true);
        assert_eq!((refused, pending), (None, false));
        assert_eq!(session.address().ip().to_string(), "192.0.2.7");

        let (refused, session, pending) = log_in(&player, signed_login(&proxy, &proxy, "{}"), true);
        assert_eq!((refused, pending), (Some(LoginError::NothingForwarded), true));
        assert_ne!(session.address().ip().to_string(), "192.0.2.7");

        // RakNet knows no identities
        let session = GeyserSession::for_test().await;
        let login = identify(&session, signed_login(&proxy, &proxy, FORWARDED), true).unwrap();
        assert_eq!(login.chain.identity.xuid, "2535412345678901");
    }

    #[tokio::test]
    async fn a_wrong_signature_leaves_the_transport_to_its_player() {
        let (player, other) = (SigningKey::generate(), SigningKey::generate());
        let (refused, _, pending) = log_in(&player, signed_login(&player, &other, "{}"), false);
        assert!(matches!(refused, Some(LoginError::Broken(_))), "{refused:?}");
        assert!(pending);
    }

    /// A login that only the client signed, or a proxy such as WaterdogPE
    fn unsigned_login(auth_type: AuthType) -> LoginPacket {
        let key = SigningKey::generate();
        let public_key = public_key(&key);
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
        for (validated, auth_type) in [
            (true, AuthType::Full),
            (true, AuthType::SelfSigned),
            (false, AuthType::Full),
            (false, AuthType::SelfSigned),
        ] {
            config.advanced.bedrock.validate_bedrock_login = validated;
            match check_login(&session, &config, unsigned_login(auth_type)).await {
                Ok(login) => assert_eq!((validated, login.chain.identity.xuid.as_str()), (false, "2535")),
                Err(error) => {
                    assert_eq!((validated, error), (true, invalid("the login isn't signed")), "{auth_type:?}");
                }
            }
        }
    }
}
