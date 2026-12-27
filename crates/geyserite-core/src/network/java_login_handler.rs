//! Handles what the Java server sends while the player logs in
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/ClientListener.java
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaLoginFinishedTranslator.java
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCustomQueryTranslator.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/ClientListener.java

use std::sync::Arc;

use geyserite_api::{AuthType, DefineNetworkChannelsState};
use geyserite_protocol_java::client_login::{ClientLogin, SettingsAnswer};
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::ClientboundCookieRequestPacket;
use geyserite_protocol_java::packets::login::{
    ClientboundApplyOptionsPacket, ClientboundCustomQueryPacket, ClientboundKeyPacket,
    ClientboundLoginDisconnectPacket, ClientboundLoginFinishedPacket, ClientboundSetupCompressionPacket,
};
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use serde_json::json;

use super::api::define_network_channels;
use super::downstream::{DownstreamReader, DownstreamSession};
use super::java_packet::{self, JavaPacketError};
use crate::auth::{JavaAccount, SessionService};
use crate::downstream_lifecycle_diagnostic::{
    record_downstream_lifecycle as record, DownstreamLifecycleEvent as Lifecycle,
};
use crate::geyser::Geyser;
use crate::session::geyser_session_adapter::{generic_reason, leave, DisconnectCause};
use crate::session::GeyserSession;
use crate::telemetry::{EndReason, LoginStep};
use crate::translator::protocol::java::JavaCookieRequestTranslator;
use crate::translator::text::parse_component;
use crate::translator::PacketTranslator;

pub struct JavaLoginHandler {
    session: Arc<GeyserSession>,
    downstream: DownstreamSession,
    login: ClientLogin,
    session_service: SessionService,
}

type Result<T> = std::result::Result<T, JavaPacketError>;

/// The packet, if it is of this type
fn read<P: MinecraftPacket + 'static>(packet: &RawPacket) -> Result<Option<P>> {
    let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Login);
    if registry.and_then(geyserite_protocol_java::PacketRegistry::get_clientbound_id::<P>) != Some(packet.id) {
        return Ok(None);
    }
    java_packet::read(&mut packet.data.clone()).map(Some)
}

impl JavaLoginHandler {
    /// `name` is the one that was sent to the server
    pub fn new(session: Arc<GeyserSession>, downstream: DownstreamSession, name: String) -> Self {
        Self { session, downstream, login: ClientLogin::new(name), session_service: SessionService::default() }
    }

    /// If a packet can't be read, or doesn't fit to the ones before it, the player leaves the server and
    /// reads why.
    ///
    /// This differs from Java on purpose. `GeyserSessionAdapter.packetError` (GeyserSessionAdapter.java:233-241)
    /// only logs such a packet, and the login goes on without it. The server waits for an answer then, and
    /// the player sees nothing until the connection times out.
    pub async fn handle_packet(&mut self, packet: RawPacket, reader: &mut DownstreamReader) {
        if let Err(error) = self.handle(packet, reader).await {
            self.session.telemetry().ends_because(EndReason::ServerError);
            let cause = Some(DisconnectCause::Other(error.to_string()));
            let reason = format!("You can't join, because the server sent something invalid during the login: {error}");
            leave(&self.session, &self.downstream, &reason.into(), cause);
        }
    }

    async fn handle(&mut self, packet: RawPacket, reader: &mut DownstreamReader) -> Result<()> {
        if let Some(key) = read::<ClientboundKeyPacket>(&packet)? {
            self.handle_key(key).await?;
        } else if let Some(compression) = read::<ClientboundSetupCompressionPacket>(&packet)? {
            record(Lifecycle::LoginCompressionSeen);
            self.login.setup_compression(compression.threshold);
        } else if let Some(apply) = read::<ClientboundApplyOptionsPacket>(&packet)? {
            let SettingsAnswer { packet: answer, settings } = self.login.apply_options(apply.options)?;
            self.downstream.send_packet(&answer)?;
            reader.apply(&settings);
        } else if let Some(finished) = read::<ClientboundLoginFinishedPacket>(&packet)? {
            let SettingsAnswer { packet: answer, settings } = self.login.finished(finished.options)?;
            self.handle_finished(finished, &answer);
            reader.apply(&settings);
        } else if let Some(disconnect) = read::<ClientboundLoginDisconnectPacket>(&packet)? {
            self.session.telemetry().ends_because(EndReason::KickedByServer);
            leave(&self.session, &self.downstream, &parse_component(&disconnect.reason), None);
        } else if let Some(query) = read::<ClientboundCustomQueryPacket>(&packet)? {
            // A vanilla client doesn't know any plugin messages in the LOGIN state, so we don't know any either.
            // Note: Fabric Networking API v1 will not let the client log in without sending this
            self.session.send_custom_query_answer(query.transaction_id, None);
        } else if let Some(request) = read::<ClientboundCookieRequestPacket>(&packet)? {
            JavaCookieRequestTranslator.translate(&self.session, request);
        }
        Ok(())
    }

    /// The server wants an encrypted connection, and maybe to know that the player owns the account
    async fn handle_key(&mut self, packet: ClientboundKeyPacket) -> Result<()> {
        let Some(profile) = self.session.java_profile() else { return Ok(()) };
        if packet.should_authenticate && profile.access_token.is_none() {
            let reason = generic_reason(&"Cannot reply to ClientboundKeyPacket without profile and access token.");
            self.session.telemetry().ends_because(EndReason::AuthenticationMismatch);
            leave(&self.session, &self.downstream, &reason, Some(DisconnectCause::UnexpectedEncryption));
            return Ok(());
        }
        let answer = self.login.key(packet)?;
        if let (Some(server_id), Some(access_token)) = (answer.session_server_id, &profile.access_token) {
            let account = JavaAccount { profile_id: profile.id, access_token: access_token.clone() };
            if let Err(error) = self.session_service.join_server(&account, &server_id).await {
                let error = error.to_string();
                let reason = json!({"translate": "disconnect.loginFailedInfo", "with": [&error]});
                self.session.telemetry().ends_because(EndReason::AuthenticationFailed);
                leave(&self.session, &self.downstream, &reason, Some(DisconnectCause::Other(error)));
                return Ok(());
            }
        }
        Ok(self.downstream.send_packet(&answer.packet)?)
    }

    /// Ported from: `JavaLoginFinishedTranslator`
    fn handle_finished(&self, packet: ClientboundLoginFinishedPacket, answer: &RawPacket) {
        record(Lifecycle::LoginFinishedSeen);
        let session = &self.session;
        let sent = self.downstream.send_packet(answer);
        record(if sent.is_ok() { Lifecycle::LoginAckQueued } else { Lifecycle::DownstreamSendFailed });
        self.downstream.set_state_sync(ProtocolState::Configuration);
        record(Lifecycle::ConfigEntered);
        session.telemetry().reached(LoginStep::JavaLogin);

        // Required, or else Floodgate players break with Spigot chunk caching
        session.set_username(packet.username);
        session.set_uuid(packet.profile_id);
        session.player_entity().base().set_uuid(packet.profile_id);

        // The others see it from the skin cache, nobody needs it here afterwards
        let skin = session.take_login_skin();
        if let Some(geyser) = Geyser::try_instance() {
            geyser.session_manager().add_session(packet.profile_id, session.clone());
            define_network_channels(session, DefineNetworkChannelsState::LoggedIn);
            // Players with a linked account have the skin of that account
            let is_linked = packet.profile_id.as_u64_pair().0 != 0;
            if session.remote_server().auth_type == AuthType::Offline || !is_linked {
                if let Some(skin) = &skin {
                    crate::skin::manager::handle_bedrock_skin(packet.profile_id, skin);
                }
            }
            session.forget_player_who_left();
            // Not before the login is complete. Otherwise the answer could arrive before the
            // Java server is ready for it.
            if let Some(uploader) = geyser.skin_uploader() {
                uploader.upload_skin(session);
            }
        }

        // Nothing needs them anymore, and they are big
        session.forget_login_data();
        // Like on Java Edition
        session.set_accepted_code_of_conduct(false);

        // What a vanilla client replies with, too
        session.send_brand();
        session.send_java_client_settings();
        record(Lifecycle::ClientInfoQueued);
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::DisconnectPacket;
    use bytes::{Bytes, BytesMut};
    use geyserite_protocol_java::packets::login::ConnectionOptions;
    use uuid::Uuid;

    use super::*;
    use crate::auth::session_service::tests::session_server;

    const BOTH: ConnectionOptions = ConnectionOptions(ConnectionOptions::ENCRYPTION | ConnectionOptions::COMPRESSION);

    /// The handler of a player who is called Steve, the reader of the connection, and what they send
    async fn login(token: Option<&str>) -> (JavaLoginHandler, DownstreamReader, impl FnMut() -> Vec<(i32, bool)>) {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        session.set_java_profile(Uuid::from_u128(5), "Steve".into(), token.map(str::to_string));
        let (downstream, reader, mut take) = DownstreamSession::with_queue().await;
        downstream.set_state_sync(ProtocolState::Login);
        session.set_downstream(downstream.clone());
        let handler = JavaLoginHandler::new(session, downstream, "Steve".into());
        let sent = move || {
            let encrypts = |packet: &RawPacket| packet.settings_after().is_some_and(|it| it.encryption.is_some());
            take().iter().map(|packet| (packet.id, encrypts(packet))).collect()
        };
        (handler, reader, sent)
    }

    async fn receive<P: MinecraftPacket + 'static>(
        handler: &mut JavaLoginHandler,
        reader: &mut DownstreamReader,
        packet: P,
    ) {
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Login).unwrap();
        let mut data = BytesMut::new();
        packet.serialize(&mut data);
        let packet = RawPacket::new(registry.get_clientbound_id::<P>().unwrap(), data.freeze());
        handler.handle_packet(packet, reader).await;
    }

    fn key(should_authenticate: bool) -> ClientboundKeyPacket {
        ClientboundKeyPacket { salt: 5, server_id: String::new(), public_key: [9; 32], should_authenticate }
    }

    #[tokio::test]
    async fn the_connection_changes_right_after_the_answer() {
        // With the last packet of the login, or with one before it
        for early in [false, true] {
            let (mut handler, mut reader, mut sent) = login(None).await;
            receive(&mut handler, &mut reader, key(false)).await;
            receive(&mut handler, &mut reader, ClientboundSetupCompressionPacket { threshold: 64 }).await;
            assert_eq!(sent(), [(1, false)]);
            assert!(!reader.codec().is_encryption_enabled() && !reader.codec().is_compression_enabled());

            if early {
                receive(&mut handler, &mut reader, ClientboundApplyOptionsPacket { options: BOTH }).await;
                assert_eq!(sent(), [(5, true)]);
                assert!(reader.codec().is_encryption_enabled());
            }
            let options = if early { ConnectionOptions::default() } else { BOTH };
            let (id, session_id) = (Uuid::from_u128(7), Uuid::from_u128(8));
            let finished = ClientboundLoginFinishedPacket::new(id, "Steve".into(), Vec::new(), session_id, options);
            receive(&mut handler, &mut reader, finished).await;
            // LoginAcknowledged, then the brand and the settings of the client
            assert_eq!(sent(), [(3, !early), (2, false), (0, false)]);
            assert!(reader.codec().is_encryption_enabled());
            assert_eq!(reader.codec().compression_threshold(), 64);
            assert_eq!(handler.downstream.state_sync(), ProtocolState::Configuration);
            assert_eq!(handler.session.player_entity().base().uuid(), id);
            assert!(!handler.session.is_closed());
        }
    }

    #[tokio::test]
    async fn the_session_server_hears_who_joins() {
        let (mut handler, mut reader, mut sent) = login(Some("synthetic")).await;
        let (service, request) = session_server("204 No Content").await;
        handler.session_service = service;
        receive(&mut handler, &mut reader, key(true)).await;
        let (_, body) = request.await.unwrap();
        assert_eq!(body["selectedProfile"], Uuid::from_u128(5).simple().to_string());
        assert_eq!(body["accessToken"], "synthetic");
        assert!(!body["serverId"].as_str().unwrap().is_empty());
        assert_eq!(sent(), [(1, false)]);
        assert!(!handler.session.is_closed());
    }

    #[tokio::test]
    async fn broken_packets_end_the_session() {
        let (mut handler, mut reader, mut sent) = login(None).await;
        handler.handle_packet(RawPacket::new(1, Bytes::from_static(&[1])), &mut reader).await;
        assert!(handler.session.is_closed() && sent().is_empty());
        let kicks = handler.session.take_sent::<DisconnectPacket>();
        let message = &kicks[0].kick_message;
        assert!(
            message.contains("You can't join, because the server sent something invalid during the login: "),
            "{message}"
        );
    }

    /// It is only for others, who get it from the skin cache
    #[tokio::test]
    async fn the_session_does_not_keep_the_skin_of_the_login() {
        let (mut handler, mut reader, _) = login(None).await;
        let session = handler.session.clone();
        let mut data = crate::auth::ClientData { game_version: "26.50".into(), ..Default::default() };
        data.skin.skin_id = "own skin of the login".into();
        data.skin.skin_data = vec![7; 64 * 64 * 4];
        session.set_client_data(data);
        assert!(
            session.client_data().unwrap().skin.skin_data.is_empty(),
            "everybody who asks for a version would copy it"
        );

        let id = Uuid::from_u128(0x5C1);
        let finished =
            ClientboundLoginFinishedPacket::new(id, "Skin".into(), Vec::new(), Uuid::new_v4(), Default::default());
        receive(&mut handler, &mut reader, finished).await;
        assert!(session.take_login_skin().is_none());
        assert_eq!(session.client_data().unwrap().game_version, "26.50");
        let shown = crate::skin::provider::fallback_skin_data(id, true);
        assert_eq!((&*shown.skin.texture_url, shown.skin.skin_data()), ("own skin of the login", vec![7; 64 * 64 * 4]));
    }

    #[tokio::test]
    async fn only_what_others_see_of_a_skin_is_kept_during_the_login() {
        let session = GeyserSession::for_test().await;
        let picture = vec![7; 64 * 64 * 4];
        let skin = crate::auth::SkinData {
            skin_data: picture.clone(),
            cape_data: picture.clone(),
            geometry_data: "{}".into(),
            persona_skin: true,
            animations: vec![crate::auth::SkinAnimation { image_data: picture.clone(), ..Default::default() }],
            ..Default::default()
        };
        let data = crate::auth::ClientData { skin, ..Default::default() };
        session.set_client_data(data);
        let skin = session.take_login_skin().unwrap();
        assert_eq!((&skin.cape_data, &*skin.geometry_data), (&picture, "{}"));
        assert!(skin.skin_data.is_empty() && skin.animations.is_empty());
    }

    #[tokio::test]
    async fn who_leaves_during_the_login_is_not_kept() {
        let (mut handler, mut reader, _sent) = login(None).await;
        // The task that reads from the client noticed it while this one handles the packet
        handler.session.disconnect("Bye");
        let id = Uuid::new_v4();
        let options = ConnectionOptions::default();
        let finished = ClientboundLoginFinishedPacket::new(id, "Gone".into(), Vec::new(), Uuid::new_v4(), options);
        receive(&mut handler, &mut reader, finished).await;
        assert_eq!(handler.session.player_entity().base().uuid(), id);
        assert!(Geyser::instance().session_manager().get_session(&id).is_none());
    }
}
