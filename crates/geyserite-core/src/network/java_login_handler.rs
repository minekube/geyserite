//! Handles what the Java server sends while the player logs in
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/ClientListener.java
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaLoginFinishedTranslator.java
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCustomQueryTranslator.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/ClientListener.java

use std::sync::Arc;

use geyserite_api::AuthType;
use geyserite_protocol_java::client_login::{ClientLogin, SettingsAnswer};
use geyserite_protocol_java::error::Result;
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

use super::downstream::{DownstreamReader, DownstreamSession};
use super::java_packet;
use crate::auth::session_service;
use crate::downstream_lifecycle_diagnostic::{
    record_downstream_lifecycle as record, DownstreamLifecycleEvent as Lifecycle,
};
use crate::geyser::Geyser;
use crate::session::geyser_session_adapter::{generic_reason, leave, DisconnectCause};
use crate::session::GeyserSession;
use crate::translator::protocol::java::JavaCookieRequestTranslator;
use crate::translator::text::parse_component;
use crate::translator::PacketTranslator;

pub struct JavaLoginHandler {
    session: Arc<GeyserSession>,
    downstream: DownstreamSession,
    login: ClientLogin,
}

/// The packet, if it is of this type
fn read<P: MinecraftPacket + 'static>(packet: &RawPacket) -> Option<P> {
    let id = MINECRAFT_CODEC.get_registry(ProtocolState::Login)?.get_clientbound_id::<P>();
    if id != Some(packet.id) {
        return None;
    }
    java_packet::read(&mut packet.data.clone())
        .inspect_err(|error| tracing::warn!("Failed to read login packet {:#x}: {error}", packet.id))
        .ok()
}

impl JavaLoginHandler {
    /// `name` is the one that the server was told
    pub fn new(session: Arc<GeyserSession>, downstream: DownstreamSession, name: String) -> Self {
        Self { session, downstream, login: ClientLogin::new(name) }
    }

    /// A server that breaks the protocol can't be used any longer
    pub async fn handle_packet(&mut self, packet: RawPacket, reader: &mut DownstreamReader) {
        if let Err(error) = self.handle(packet, reader).await {
            let cause = Some(DisconnectCause::Other(error.to_string()));
            leave(&self.session, &self.downstream, &generic_reason(&error), cause);
        }
    }

    async fn handle(&mut self, packet: RawPacket, reader: &mut DownstreamReader) -> Result<()> {
        if let Some(request) = read::<ClientboundKeyPacket>(&packet) {
            self.handle_encryption(request).await?;
        } else if let Some(finished) = read::<ClientboundLoginFinishedPacket>(&packet) {
            let SettingsAnswer { packet: answer, settings } = self.login.finished(finished.options)?;
            self.handle_finished(finished, &answer);
            reader.apply(&settings);
        } else if let Some(disconnect) = read::<ClientboundLoginDisconnectPacket>(&packet) {
            leave(&self.session, &self.downstream, &parse_component(&disconnect.reason), None);
        } else if let Some(compression) = read::<ClientboundSetupCompressionPacket>(&packet) {
            record(Lifecycle::LoginCompressionSeen);
            self.login.setup_compression(compression.threshold);
        } else if let Some(request) = read::<ClientboundApplyOptionsPacket>(&packet) {
            let SettingsAnswer { packet: answer, settings } = self.login.apply_options(request.options)?;
            // Fails only if the connection is gone, which reading notices as well
            let _ = self.downstream.send_packet(&answer);
            reader.apply(&settings);
        } else if let Some(query) = read::<ClientboundCustomQueryPacket>(&packet) {
            // A vanilla client doesn't know any plugin messages in the LOGIN state, so we don't know any either.
            // Note: Fabric Networking API v1 will not let the client log in without sending this
            self.session.send_custom_query_answer(query.transaction_id, None);
        } else if let Some(request) = read::<ClientboundCookieRequestPacket>(&packet) {
            JavaCookieRequestTranslator.translate(&self.session, request);
        }
        Ok(())
    }

    /// Answers a server that wants to encrypt the connection, and mostly to know who the player is
    async fn handle_encryption(&mut self, request: ClientboundKeyPacket) -> Result<()> {
        let account = self.session.java_profile().and_then(|it| Some((it.id, it.access_token.clone()?)));
        if request.should_authenticate && account.is_none() {
            let reason = generic_reason(&"Cannot reply to ClientboundKeyPacket without profile and access token.");
            leave(&self.session, &self.downstream, &reason, Some(DisconnectCause::UnexpectedEncryption));
            return Ok(());
        }
        let answer = self.login.key(request)?;
        if let (Some(server_id), Some((profile_id, access_token))) = (answer.session_server_id, account) {
            if let Err(error) = session_service::join_server(&access_token, profile_id, &server_id).await {
                let error = error.to_string();
                let reason = json!({"translate": "disconnect.loginFailedInfo", "with": [&error]});
                leave(&self.session, &self.downstream, &reason, Some(DisconnectCause::Other(error)));
                return Ok(());
            }
        }
        let _ = self.downstream.send_packet(&answer.packet);
        Ok(())
    }

    /// Ported from: `JavaLoginFinishedTranslator`
    fn handle_finished(&self, packet: ClientboundLoginFinishedPacket, answer: &RawPacket) {
        record(Lifecycle::LoginFinishedSeen);
        let session = &self.session;
        let sent = self.downstream.send_packet(answer);
        record(if sent.is_ok() { Lifecycle::LoginAckQueued } else { Lifecycle::DownstreamSendFailed });
        self.downstream.set_state_sync(ProtocolState::Configuration);
        record(Lifecycle::ConfigEntered);

        // Required, or else Floodgate players break with Spigot chunk caching
        session.set_username(packet.username);
        session.set_uuid(packet.profile_id);
        session.player_entity().base().set_uuid(packet.profile_id);

        if let Some(geyser) = Geyser::try_instance() {
            geyser.session_manager().add_session(packet.profile_id, session.clone());
            // Players with a linked account have the skin of that account
            let is_linked = packet.profile_id.as_u64_pair().0 != 0;
            if session.remote_server().auth_type == AuthType::Offline || !is_linked {
                if let Some(client_data) = session.client_data() {
                    crate::skin::manager::handle_bedrock_skin(packet.profile_id, &client_data);
                }
            }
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
