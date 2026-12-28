//! How a session logs in, connects to the Java server and ends
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java
//! Ported from: org/geysermc/geyser/event/type/SessionDisconnectEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java

use std::collections::HashMap;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{DisconnectPacket, SetTimePacket, TransferPacket};
use geyserite_api::{DefineNetworkChannelsState, EventBus, RemoteServer, SessionDisconnectEvent, SessionLoginEvent};
use geyserite_minecraft_auth::{JavaAuthManager, MicrosoftAuthError};
use serde_json::Value;
use uuid::Uuid;

pub use super::connection::SessionConnection;
use super::pending_auth::AuthenticationTask;
use super::{geyser_session_adapter, session_disconnect_listener, GeyserSession};
use crate::geyser::Geyser;
use crate::network::api::define_network_channels;
use crate::network::JoinAddress;
use crate::privacy::runtime_detail;
use crate::telemetry::{EndReason, LoginStep};
use crate::text::GeyserLocale;
use crate::translator::text::{convert_component_to_plain_text, convert_message};
use crate::util::login_encryption;

/// Who the player is on the Java server. Has no `Debug`, because the token is a secret.
pub struct JavaProfile {
    pub id: Uuid,
    pub name: String,
    /// Proves to servers in online mode that the profile belongs to the player
    pub access_token: Option<String>,
}

impl GeyserSession {
    /// The Java server the player joins, which an extension can change when they log in
    pub fn remote_server(&self) -> RemoteServer {
        self.remote_server.read().clone()
    }

    /// Who the player is on the Java server, `None` before they logged in
    pub fn java_profile(&self) -> Option<Arc<JavaProfile>> {
        self.java_profile.read().clone()
    }

    pub(crate) fn set_java_profile(&self, id: Uuid, name: String, access_token: Option<String>) {
        *self.java_profile.write() = Some(Arc::new(JavaProfile { id, name, access_token }));
    }

    /// Whether the player is on a server already, which is logged
    fn refuses_login(&self) -> bool {
        let logged_in = self.is_logged_in();
        if logged_in {
            let name = runtime_detail(&self.bedrock_username()).to_string();
            tracing::error!("{}", GeyserLocale::get_locale_string_log_args("geyser.auth.already_loggedin", &[&name]));
        }
        logged_in
    }

    /// Joins a server that doesn't ask Mojang who the player is
    pub fn authenticate(&self, username: &str) {
        if self.refuses_login() {
            return;
        }
        self.set_logging_in(true);
        // Java names have no spaces
        self.set_java_profile(Uuid::new_v4(), username.replace(' ', "_"), None);
        self.connect_downstream();
    }

    /// Joins with a Microsoft login of an earlier session
    pub fn authenticate_with_auth_chain(&self, chain: String) {
        let Some(session) = self.get_arc() else { return };
        if self.refuses_login() {
            return;
        }
        self.set_logging_in(true);
        // Who leaves meanwhile isn't kept until Microsoft has answered
        let player = Arc::downgrade(&session);
        tokio::spawn(async move {
            let login = refresh_login(&chain).await;
            let Some(session) = player.upgrade().filter(|session| !session.is_closed()) else { return };
            match login {
                Ok(login) => {
                    session.use_login(&login);
                    session.save_login(&login);
                    session.connect_downstream();
                }
                Err(error) => {
                    tracing::error!(
                        "Error while attempting to use auth chain for {}! {}",
                        runtime_detail(&session.bedrock_username()),
                        runtime_detail(&error)
                    );
                    // The window needs a world to be shown in. It waits until the player is in it.
                    session.connect();
                    login_encryption::build_and_show_token_expired_window(&session);
                }
            }
        });
    }

    /// Asks the player to log in with their browser
    pub fn authenticate_with_microsoft_code(&self, offline_access: bool) {
        let Some(geyser) = Geyser::try_instance() else { return };
        if self.refuses_login() {
            return;
        }
        self.set_logging_in(true);

        // This just looks cool
        self.send_packet(&SetTimePacket { time: 16000 });

        let xuid = self.xuid().unwrap_or_default();
        let task = geyser.pending_microsoft_authentication().get_or_create_task(&xuid);
        if task.result().is_some() {
            self.on_microsoft_login_complete(&task);
            return;
        }
        self.start_microsoft_login(&task, offline_access);
    }

    /// The login goes on without the player, who may leave the game meanwhile. It doesn't keep the
    /// session, as it can take minutes, and longer if many others log in.
    fn start_microsoft_login(&self, task: &Arc<AuthenticationTask>, offline_access: bool) {
        let Some(session) = self.get_arc() else { return };
        task.reset_running_flow();
        let waiting = Arc::downgrade(&session);
        let player = waiting.clone();
        task.perform_login_attempt(
            offline_access,
            move |code| {
                if let Some(session) = waiting.upgrade().filter(|session| !session.is_closed()) {
                    login_encryption::build_and_show_microsoft_code_window(&session, code);
                }
            },
            move |task| {
                if let Some(session) = player.upgrade() {
                    session.on_microsoft_login_complete(task);
                }
            },
        );
    }

    /// Joins the server if the player finished their login in the browser. Returns whether they did.
    pub fn on_microsoft_login_complete(&self, task: &AuthenticationTask) -> bool {
        if self.is_closed() {
            return false;
        }
        // The player is here, nobody else needs it
        task.cleanup();
        let Some(login) = task.result() else { return false };
        match login.as_ref() {
            Ok(login) => {
                self.use_login(login);
                self.connect_downstream();
                self.save_login(login);
                true
            }
            Err(error) => {
                tracing::error!("Failed to log in with Microsoft code! {}", runtime_detail(error));
                self.telemetry().ends_because(EndReason::AuthenticationFailed);
                match error {
                    // An account without Java Edition
                    MicrosoftAuthError::NoMinecraftProfile => {
                        self.disconnect(&self.translate("geyser.network.remote.invalid_account"));
                    }
                    error => self.disconnect(&error.to_string()),
                }
                false
            }
        }
    }

    fn use_login(&self, login: &JavaAuthManager) {
        if let (Some(profile), Some(token)) = (login.minecraft_profile(), login.minecraft_token()) {
            self.set_java_profile(profile.id, profile.name.clone(), Some(token.token.clone()));
        }
    }

    fn save_login(&self, login: &JavaAuthManager) {
        let Some(geyser) = Geyser::try_instance() else { return };
        match login.to_json() {
            Ok(chain) => geyser.save_auth_chain(&self.bedrock_username(), chain),
            Err(_) => tracing::error!("Unable to write saved refresh tokens!"),
        }
    }

    /// Joins the Java server, once it is known who the player is
    fn connect_downstream(&self) {
        let Some(session) = self.get_arc() else { return };
        let connection = Box::new(SessionConnection::new(session.clone()));
        let mut event = SessionLoginEvent::new(connection, self.remote_server(), HashMap::new());
        if let Some(geyser) = Geyser::try_instance() {
            geyser.event_bus().fire(&mut event);
        }
        if event.is_cancelled() {
            self.telemetry().ends_because(EndReason::Extension);
            self.disconnect(event.disconnect_reason().unwrap_or("disconnect.disconnected"));
            return;
        }
        define_network_channels(&session, DefineNetworkChannelsState::Authenticated);
        *self.cookies.write() = event.cookies().clone();
        *self.remote_server.write() = event.remote_server().clone();

        self.telemetry().reached(LoginStep::Authentication);
        self.start_ticking();
        tokio::spawn(geyser_session_adapter::run(session));
    }

    /// Ends the session with a text that is shown to the player
    pub fn disconnect(&self, reason: &str) {
        self.disconnect_with(&Value::from(reason));
    }

    /// Ends the session. The reason is a component, as Java servers send it.
    ///
    /// Ported from: `GeyserSession.disconnect(Component)`
    pub fn disconnect_with(&self, reason: &Value) {
        // Leaving the Java server ends up here again
        let mut told = Ok(());
        if !self.disconnecting.swap(true, Ordering::AcqRel) {
            // Also runs listeners of extensions. If something panics, the player is still gone: nobody
            // else would remove them, and they could never join again.
            told = catch_unwind(AssertUnwindSafe(|| self.tell_everybody(reason)));
            if told.is_err() {
                self.upstream().read().close();
            }
            self.forget_player();
        }

        // Whatever went wrong above, the player doesn't stay on the Java server
        if let Some(downstream) = self.downstream().read().as_ref() {
            downstream.close();
        }
        self.stop_ticking();
        self.clear_queued_immediately_packets();
        // The session has to be closed before its lookups are cancelled
        let was_closed = self.closed.swap(true, Ordering::AcqRel);
        self.erosion().close();
        self.camera_view().on_disconnect();
        if !was_closed {
            if let Some(geyser) = Geyser::try_instance() {
                geyser.players_changed();
            }
            // After everything that waits already
            self.execute_in_event_loop(Self::forget_world);
        }
        if let Err(panic) = told {
            resume_unwind(panic);
        }
    }

    /// Tells the extensions, the Java server and the client why the session ends
    fn tell_everybody(&self, reason: &Value) {
        #[cfg(test)]
        assert!(!self.panics_at_the_end.load(Ordering::Acquire), "a bug");
        self.set_logged_in(false);
        let locale = self.locale();
        let geyser = Geyser::try_instance();

        let mut message = convert_component_to_plain_text(&reason.to_string(), &locale);
        let authenticated = self.auth_chain_data().is_some() && self.client_data().is_some();
        // Extensions only hear about players who told who they are
        if authenticated {
            // Geyser's own listener comes first in Java, too
            if let Some(better) = session_disconnect_listener::on_session_disconnect(reason, &locale) {
                message = better;
            }
            if let (Some(geyser), Some(session)) = (geyser, self.get_arc()) {
                let mut event = SessionDisconnectEvent::new(Box::new(SessionConnection::new(session)), message);
                geyser.event_bus().fire(&mut event);
                message = event.disconnect_reason().to_owned();
            }
        }

        // Nothing can be sent after the connections are closed. This may be another thread than the one
        // of the event loop, but now the order of the last packets matters less.
        self.hand_over_packets();
        let downstream = self.downstream().read().clone();
        match downstream {
            Some(downstream) => {
                if downstream.close() {
                    geyser_session_adapter::disconnected(self, reason, None);
                }
            }
            // Leaving a server is logged, but there is none yet
            None => {
                let from = crate::privacy::runtime_address(self.address()).to_string();
                let reason = runtime_detail(&convert_message(&reason.to_string(), &locale)).to_string();
                tracing::info!(
                    "{} ({})",
                    GeyserLocale::get_locale_string_log_args("geyser.network.disconnect", &[&from, &reason]),
                    self.telemetry().usage(self)
                );
            }
        }

        if !self.upstream().read().is_closed() {
            self.upstream().read().sent_away();
            self.send_packet(&DisconnectPacket { kick_message: message, ..Default::default() });
            self.hand_over_packets();
            self.upstream().read().close();
        }

        #[cfg(feature = "packet-capture")]
        if let Some(recorder) = self.packet_recorder() {
            if recorder.flush().is_err() {
                tracing::warn!("Packet trace is incomplete and must not be published");
            }
        }
    }

    /// Lets go of everything large, and of what extensions gave us. Their handlers can have the
    /// connection of the player, which then would keep the session, and the session the handlers.
    /// Extensions may still have the connection afterwards, but only find a player who has nothing.
    ///
    /// No Java counterpart: there the garbage collector finds both.
    fn forget_world(&self) {
        self.chunk_cache().write().clear();
        self.entity_cache().read().clear();
        self.recipe_cache().clear_registered_recipes();
        self.java_registry_cache().clear();
        self.java_registry_cache().load_tags(HashMap::new());
        *self.component_cache().write() = Default::default();
        self.forget_handlers();
    }

    /// Also for handlers that come after the session was closed
    pub(crate) fn forget_handlers(&self) {
        self.form_cache().clear();
        self.clear_latency_pings();
        self.network().clear();
    }

    /// Removes what the proxy knows about the player, unless the same player is already back.
    fn forget_player(&self) {
        if let Some(geyser) = Geyser::try_instance() {
            geyser.session_manager().remove_session(self);
        }
        let uuid = self.player_entity().base().uuid();
        if crate::skin::provider::connection_by_uuid(&uuid).is_none() {
            crate::skin::provider::remove_bedrock_skin(&uuid);
        }
    }

    /// To be called after the player became known. If they left at the same time, nobody else would
    /// remove them anymore, and they could never join again.
    pub(crate) fn forget_player_who_left(&self) {
        if self.is_disconnecting() {
            self.forget_player();
        }
    }

    /// Sends the player to another Bedrock server
    pub fn transfer(&self, address: &str, port: u16) {
        self.telemetry().ends_because(EndReason::Transferred);
        self.send_packet(&TransferPacket::new(address, port));
    }

    /// Where the player wanted to join, `None` before they sent their login
    pub fn join_address(&self) -> Option<JoinAddress> {
        let server_address = self.client_data()?.server_address;
        Some(JoinAddress::parse(&server_address, Geyser::current_config().bedrock.port))
    }

    /// A text of Geyser in the language of the player
    pub fn translate(&self, key: &str) -> String {
        GeyserLocale::get_player_locale_string(key, &self.locale(), &[])
    }
}

/// Makes a saved login usable again
async fn refresh_login(chain: &str) -> anyhow::Result<JavaAuthManager> {
    let mut login = JavaAuthManager::from_json(chain, Geyser::oauth_config())?;
    login.get_minecraft_profile().await?;
    login.get_minecraft_token().await?;
    Ok(login)
}

#[cfg(test)]
mod tests {
    use super::super::pending_auth::PendingMicrosoftAuthentication;
    use super::*;

    #[tokio::test]
    async fn a_microsoft_login_does_not_keep_who_left() {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        let pending = Arc::new(PendingMicrosoftAuthentication::new(60));
        let task = pending.get_or_create_task("1");
        session.start_microsoft_login(&task, false);

        let left = Arc::downgrade(&session);
        drop(session);
        assert!(left.upgrade().is_none());
        // It would ask Microsoft in a second
        task.reset_running_flow();
    }
}
