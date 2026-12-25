//! Handles what the Java server sends while the player logs in
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/ClientListener.java
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaLoginFinishedTranslator.java
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCustomQueryTranslator.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/ClientListener.java

use std::sync::Arc;

use geyserite_api::{AuthType, DefineNetworkChannelsState};
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::ClientboundCookieRequestPacket;
use geyserite_protocol_java::packets::login::{
    ClientboundCustomQueryPacket, ClientboundLoginCompressionPacket, ClientboundLoginDisconnectPacket,
    ClientboundLoginFinishedPacket, ClientboundLoginHelloPacket, ServerboundLoginAcknowledgedPacket,
};
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use serde_json::json;

use super::api::define_network_channels;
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
    pub fn new(session: Arc<GeyserSession>, downstream: DownstreamSession) -> Self {
        Self { session, downstream }
    }

    pub async fn handle_packet(&self, packet: RawPacket, reader: &mut DownstreamReader) {
        if let Some(request) = read::<ClientboundLoginHelloPacket>(&packet) {
            self.handle_encryption(request, reader).await;
        } else if let Some(finished) = read::<ClientboundLoginFinishedPacket>(&packet) {
            self.handle_finished(finished);
        } else if let Some(disconnect) = read::<ClientboundLoginDisconnectPacket>(&packet) {
            leave(&self.session, &self.downstream, &parse_component(&disconnect.reason), None);
        } else if let Some(compression) = read::<ClientboundLoginCompressionPacket>(&packet) {
            record(Lifecycle::LoginCompressionSeen);
            if compression.threshold >= 0 {
                reader.enable_compression(compression.threshold);
                let _ = self.downstream.enable_compression(compression.threshold);
            }
        } else if let Some(query) = read::<ClientboundCustomQueryPacket>(&packet) {
            // A vanilla client doesn't know any plugin messages in the LOGIN state, so we don't know any either.
            // Note: Fabric Networking API v1 will not let the client log in without sending this
            self.session.send_custom_query_answer(query.transaction_id, None);
        } else if let Some(request) = read::<ClientboundCookieRequestPacket>(&packet) {
            JavaCookieRequestTranslator.translate(&self.session, request);
        }
    }

    /// Answers a server that wants to encrypt the connection, and mostly to know who the player is
    async fn handle_encryption(&self, request: ClientboundLoginHelloPacket, reader: &mut DownstreamReader) {
        let Some(profile) = self.session.java_profile() else { return };
        let secret: [u8; 16] = rand::random();
        if request.should_authenticate {
            let Some(access_token) = &profile.access_token else {
                let reason = generic_reason(&"Cannot reply to ClientboundHelloPacket without profile and access token.");
                leave(&self.session, &self.downstream, &reason, Some(DisconnectCause::UnexpectedEncryption));
                return;
            };
            let server_id = session_service::server_id(&request.server_id, &request.public_key, &secret);
            if let Err(error) = session_service::join_server(access_token, profile.id, &server_id).await {
                let error = error.to_string();
                let reason = json!({"translate": "disconnect.loginFailedInfo", "with": [&error]});
                leave(&self.session, &self.downstream, &reason, Some(DisconnectCause::Other(error)));
                return;
            }
        }
        match session_service::key_packet(&request, &secret) {
            Ok(answer) => {
                // The server starts to encrypt with its next packet, and expects ours to be after the answer
                let _ = self.downstream.send(&answer);
                let _ = self.downstream.enable_encryption(secret);
                reader.enable_encryption(&secret);
            }
            Err(error) => {
                let cause = Some(DisconnectCause::Other(error.to_string()));
                leave(&self.session, &self.downstream, &generic_reason(&error), cause);
            }
        }
    }

    /// Ported from: `JavaLoginFinishedTranslator`
    fn handle_finished(&self, packet: ClientboundLoginFinishedPacket) {
        record(Lifecycle::LoginFinishedSeen);
        let session = &self.session;
        let sent = self.downstream.send(&ServerboundLoginAcknowledgedPacket::new());
        record(if sent.is_ok() { Lifecycle::LoginAckQueued } else { Lifecycle::DownstreamSendFailed });
        self.downstream.set_state_sync(ProtocolState::Configuration);
        record(Lifecycle::ConfigEntered);

        // Required, or else Floodgate players break with Spigot chunk caching
        session.set_username(packet.username);
        session.set_uuid(packet.profile_id);
        session.player_entity().base().set_uuid(packet.profile_id);

        if let Some(geyser) = Geyser::try_instance() {
            geyser.session_manager().add_session(packet.profile_id, session.clone());
            define_network_channels(session, DefineNetworkChannelsState::LoggedIn);
            // Players with a linked account have the skin of that account
            let is_linked = packet.profile_id.as_u64_pair().0 != 0;
            if session.remote_server().auth_type == AuthType::Offline || !is_linked {
                if let Some(client_data) = session.client_data() {
                    crate::skin::manager::handle_bedrock_skin(packet.profile_id, &client_data);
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
    use uuid::Uuid;

    use super::*;

    #[tokio::test]
    async fn who_leaves_during_the_login_is_not_kept() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (downstream, _reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
        let session = GeyserSession::shared_for_test().await;
        let profile_id = Uuid::new_v4();
        let finished = ClientboundLoginFinishedPacket {
            profile_id,
            username: "Gone".into(),
            properties: Vec::new(),
            session_id: Uuid::new_v4(),
        };
        // The task that reads from the client noticed it while this one handles the packet
        session.disconnect("Bye");
        JavaLoginHandler::new(session, downstream).handle_finished(finished);
        assert!(Geyser::instance().session_manager().get_session(&profile_id).is_none());
    }
}
