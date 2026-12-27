//! The life of the connection to the Java server
//!
//! Ported from: org/geysermc/geyser/session/GeyserSessionAdapter.java
//! Ported from: org/geysermc/mcprotocollib/protocol/ClientListener.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSessionAdapter.java

use std::io;
use std::sync::{Arc, LazyLock};

use geyserite_api::{AuthType, RemoteServer};
use geyserite_protocol_java::codec::ReceivedPacket;
use geyserite_protocol_java::minecraft_codec::{MINECRAFT_CODEC, PROTOCOL_VERSION};
use geyserite_protocol_java::packet::{read_key, RawPacket};
use geyserite_protocol_java::packets::clientbound::{
    ClientboundChunkBatchStartPacket, ClientboundCustomPayloadPacket, ClientboundDisconnectPacket,
    ClientboundKeepAlivePacket, ClientboundLowDiskSpaceWarningPacket, ClientboundStartConfigurationPacket,
    ClientboundTransferPacket,
};
use geyserite_protocol_java::packets::handshake::{ClientIntentionPacket, HandshakeIntent};
use geyserite_protocol_java::packets::login::ServerboundLoginHelloPacket;
use geyserite_protocol_java::{MinecraftPacket, ProtocolState};
use serde_json::{json, Value};
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;

use super::event_loop::{self, AnswersFrom};
use super::slow_client::LONGEST_PAUSE;
use super::GeyserSession;
use crate::downstream_lifecycle_diagnostic::{
    record_downstream_lifecycle as record, DownstreamLifecycleEvent as Lifecycle,
};
use crate::erosion::packet::PLUGIN_MESSAGE;
use crate::geyser::Geyser;
use crate::network::downstream::{self, proxy_protocol_header, DownstreamReader, DownstreamSession, ReadError};
use crate::network::java_config_handler::JavaConfigHandler;
use crate::network::java_handler::JavaPacketHandler;
use crate::network::java_login_handler::JavaLoginHandler;
use crate::network::place::LONGEST_IN_WORK;
use crate::network::unhandled_packets::java_packet_name;
use crate::privacy::runtime_detail;
use crate::telemetry::{EndReason, LoginStep};
use crate::text::{GeyserLocale, MinecraftLocale};
use crate::translator::text::convert_message;
use crate::util::floodgate;
use crate::util::web_utils::resolve_server;

const FLOODGATE_DOWNLOAD_LOCATION: &str = "https://geysermc.org/download#floodgate";

/// What went wrong with the connection
#[derive(Debug)]
pub enum DisconnectCause {
    /// The server wants to ask Mojang about a player who has no Java account here
    UnexpectedEncryption,
    /// Nobody answered
    Connect(String),
    Other(String),
}

/// Connects the session to its server and stays until one of them leaves
pub async fn run(session: Arc<GeyserSession>) {
    let connection = tokio::spawn(run_connection(session.clone()));
    watch(session, connection).await;
}

/// Ends the session if handling its connection panics. Otherwise the player would stay on the
/// server, with nobody to answer it.
///
/// It gets the task and not what runs in it, or it would keep room for that as well as long as the player stays.
async fn watch(session: Arc<GeyserSession>, connection: JoinHandle<()>) {
    if connection.await.is_err_and(|error| error.is_panic()) {
        session.telemetry().ends_because(EndReason::InternalError);
        session.disconnect_with(&generic_reason(&"An internal error occurred"));
    }
}

async fn run_connection(session: Arc<GeyserSession>) {
    let server = session.remote_server();
    // In a box, as the task would keep the room for connecting as long as the player stays
    let (downstream, mut reader) = match Box::pin(connect(&session, &server)).await {
        Ok(connection) => connection,
        Err(error) => {
            record(Lifecycle::TcpConnectFailed);
            let reason = generic_reason(&error);
            let cause = match error.kind() {
                io::ErrorKind::ConnectionRefused | io::ErrorKind::TimedOut | io::ErrorKind::NetworkUnreachable => {
                    DisconnectCause::Connect(error.to_string())
                }
                _ => DisconnectCause::Other(error.to_string()),
            };
            if !session.is_closed() {
                session.telemetry().ends_because(EndReason::ServerUnreachable);
                disconnected(&session, &reason, Some(cause));
            }
            return;
        }
    };
    record(Lifecycle::TcpConnected);
    session.telemetry().reached(LoginStep::JavaConnect);
    session.set_downstream(downstream.clone());
    // The player may have left while the server took its time to answer
    if session.is_disconnecting() {
        downstream.close();
        return;
    }

    let Some(profile) = session.java_profile() else { return };
    let hostname = match handshake_hostname(&session, &server) {
        Ok(hostname) => hostname,
        Err(error) => {
            const MESSAGE: &str = "geyser.auth.floodgate.encrypt_fail";
            tracing::error!("{} {error}", GeyserLocale::get_locale_string_log(MESSAGE));
            session.telemetry().ends_because(EndReason::AuthenticationFailed);
            session.disconnect(&session.translate(MESSAGE));
            return;
        }
    };
    // Never `Transfer`, not even after `SessionLoginEvent::set_transferring`: Geyser does the same,
    // and a server that doesn't accept transfers would refuse the player
    let intent = HandshakeIntent::Login;
    send(
        &downstream,
        &ClientIntentionPacket::new(PROTOCOL_VERSION, hostname, server.port, intent),
        Lifecycle::HandshakeQueued,
    );
    downstream.set_state_sync(ProtocolState::Login);
    send(&downstream, &ServerboundLoginHelloPacket::new(profile.name.clone(), profile.id), Lifecycle::LoginHelloQueued);

    connected(&session, &server, &profile.name);
    // As in Java, the server waits for it. Otherwise the first texts would be in English.
    tokio::select! {
        () = session.wait_for_language() => {}
        () = downstream.closed() => {}
    }
    receive(&session, &downstream, &mut reader, profile.name.clone()).await;
    record(Lifecycle::DownstreamClosed);
}

fn send<P: MinecraftPacket + 'static>(downstream: &DownstreamSession, packet: &P, queued: Lifecycle) {
    // Fails only if the connection is gone, which reading notices as well
    record(if downstream.send(packet).is_ok() { queued } else { Lifecycle::DownstreamSendFailed });
}

async fn connect(session: &GeyserSession, server: &RemoteServer) -> io::Result<(DownstreamSession, DownstreamReader)> {
    let address = resolve_server(server).await.map_err(|error| io::Error::new(io::ErrorKind::NotFound, error))?;
    let haproxy = Geyser::try_instance().is_some_and(|geyser| geyser.config().advanced.java.use_haproxy_protocol);
    let preamble = haproxy.then(|| proxy_protocol_header(session.address(), address));
    #[cfg_attr(not(feature = "packet-capture"), expect(unused_mut, reason = "only the capture changes it"))]
    let (mut downstream, reader) = DownstreamSession::connect(address, preamble).await?;
    #[cfg(feature = "packet-capture")]
    if let Some(session) = session.get_arc() {
        downstream.capture_for(Arc::downgrade(&session));
    }
    Ok((downstream, reader))
}

/// The longest name of a server that Java reads without changes to it
const MAX_HOSTNAME_LENGTH: usize = 255;

/// The name of the server the player joins. Floodgate gets who they are with it.
///
/// Ported from: `GeyserSessionAdapter.packetSending`
fn handshake_hostname(session: &GeyserSession, server: &RemoteServer) -> anyhow::Result<String> {
    let client_data = session.client_data();
    let forward = Geyser::try_instance().is_some_and(|geyser| geyser.config().remote.forward_hostname);
    let join_address = session.join_address().filter(|address| forward && !address.host.trim().is_empty());
    let hostname = join_address.map_or_else(|| server.address.clone(), |address| address.host);
    if server.auth_type != AuthType::Floodgate {
        // A null character would let the player pretend to be somebody else
        floodgate::validate_java_handshake_hostname(&hostname)?;
        return Ok(hostname);
    }
    let cipher = Geyser::try_instance()
        .and_then(Geyser::floodgate_cipher)
        .ok_or_else(|| anyhow::anyhow!("there is no Floodgate key"))?;
    let client_data = client_data.ok_or_else(|| anyhow::anyhow!("the player didn't tell about their device"))?;
    let subscriber = Geyser::try_instance().and_then(Geyser::skin_uploader).and_then(|uploader| uploader.subscriber());
    let suffix = |subscriber| {
        cipher.hostname_suffix(
            &hostname,
            &client_data.game_version,
            &session.bedrock_username(),
            &session.xuid().unwrap_or_default(),
            client_data.device_os as i32,
            &client_data.language_code,
            client_data.ui_profile as i32,
            client_data.current_input_mode as i32,
            session.address().ip(),
            subscriber,
        )
    };
    let hostname = suffix(subscriber.as_ref().map(|(id, code)| (*id, code.as_str())))?;
    // Without the subscriber we send the skins to the server ourselves, so a name that is too long
    // for a server without Floodgate's changes, like a proxy, can do without it
    if hostname.len() > MAX_HOSTNAME_LENGTH && subscriber.is_some() {
        return Ok(suffix(None)?);
    }
    Ok(hostname)
}

/// Ported from: `GeyserSessionAdapter.connected`
fn connected(session: &GeyserSession, server: &RemoteServer, name: &str) {
    session.set_logging_in(false);
    session.set_logged_in(true);
    let bedrock_name = runtime_detail(&session.bedrock_username()).to_string();
    let args = [&bedrock_name, &runtime_detail(name).to_string(), &runtime_detail(&server.address).to_string()];
    tracing::info!(
        "{}",
        GeyserLocale::get_locale_string_log_args("geyser.network.remote.connect", &args.map(String::as_str))
    );
    if let Some(profile) = session.java_profile() {
        session.set_uuid(profile.id);
        session.set_username(profile.name.clone());
        session.player_entity().base().set_uuid(profile.id);
    }
    tell_about_loading(session, MinecraftLocale::is_locale_loaded("en_us"));
}

/// Until the English texts were downloaded for the first time, joining can take a while
fn tell_about_loading(session: &GeyserSession, is_english_loaded: bool) {
    if session.locale().eq_ignore_ascii_case("en_us") && !is_english_loaded {
        // Only players with this language see it
        session.send_message("Loading your locale (en_us); if this isn't already downloaded, this may take some time");
    }
}

/// Ported from: `GeyserSessionAdapter.disconnected`
pub fn disconnected(session: &GeyserSession, reason: &Value, cause: Option<DisconnectCause>) {
    session.set_logging_in(false);
    let server = session.remote_server();
    let locale = session.locale();

    let better_message = match cause {
        Some(DisconnectCause::UnexpectedEncryption) if server.auth_type != AuthType::Floodgate => {
            // They may be looking for Floodgate
            tracing::warn!(
                "{}",
                GeyserLocale::get_locale_string_log_args(
                    "geyser.network.remote.floodgate_explanation_standalone",
                    &[FLOODGATE_DOWNLOAD_LOCATION]
                )
            );
            Some("geyser.network.remote.authentication_type_mismatch")
        }
        Some(DisconnectCause::UnexpectedEncryption) => {
            tracing::warn!(
                "{}",
                GeyserLocale::get_locale_string_log("geyser.network.remote.floodgate_login_error_standalone")
            );
            Some("geyser.network.remote.floodgate_login_error")
        }
        Some(DisconnectCause::Connect(_)) => Some("geyser.network.remote.server_offline"),
        _ => None,
    }
    .map(|key| session.translate(key));

    let message = better_message.clone().unwrap_or_else(|| convert_message(&reason.to_string(), &locale));
    let args = [
        runtime_detail(&session.bedrock_username()).to_string(),
        runtime_detail(&server.address).to_string(),
        runtime_detail(&message).to_string(),
    ];
    tracing::info!(
        "{} ({})",
        GeyserLocale::get_locale_string_log_args(
            "geyser.network.remote.disconnect",
            &args.each_ref().map(String::as_str)
        ),
        session.telemetry().usage(session)
    );
    if let Some(DisconnectCause::Connect(error) | DisconnectCause::Other(error)) = &cause {
        tracing::error!("{}", runtime_detail(error));
    }

    // Not logged in means that the session ended already and left the server because of it
    if (!session.is_closed() && session.is_logged_in()) || cause.is_some() {
        match better_message {
            Some(message) => session.disconnect(&message),
            None => session.disconnect_with(reason),
        }
    }
    session.set_logged_in(false);
}

/// Leaves the server, if that didn't happen yet
pub fn leave(session: &GeyserSession, downstream: &DownstreamSession, reason: &Value, cause: Option<DisconnectCause>) {
    if downstream.close() {
        disconnected(session, reason, cause);
    }
}

pub fn generic_reason(error: &dyn std::fmt::Display) -> Value {
    json!({"translate": "disconnect.genericReason", "with": [format!("Internal Exception: {error}")]})
}

/// How many players have large packets, which are chunks nearly always, translated and compressed at the same time.
/// Everybody gets a place in the order in which they asked, and what waits for one stays as the server sent it.
static LARGE_IN_WORK: Semaphore = Semaphore::const_new(PLACES);
const PLACES: usize = 16;

/// With many small chunks one player would have the places of all others. With only one of them the next chunk could
/// not be translated while the one before is compressed.
const PLACES_OF_A_PLAYER: usize = 2;

/// Whether a packet with so many bytes needs one of these places. The largest don't, as only one player at a time has
/// one anyway, and everybody else with such a packet would wait as well.
fn needs_place(size: usize) -> bool {
    const LARGE_PACKET: usize = 4 * 1024;
    size > LARGE_PACKET && size <= downstream::LARGE_PACKET
}

/// Gives the place back once everything is translated and compressed that waits now, or if that takes too long, as
/// something else must hold it up then
fn give_back_when_done(session: Arc<GeyserSession>, place: impl Send + 'static) {
    tokio::spawn(async move {
        let is_done = async {
            session.wait_for_event_loop().await;
            let compressed = session.upstream().read().wait_until_compressed();
            compressed.await;
        };
        let _ = tokio::time::timeout(LONGEST_IN_WORK, is_done).await;
        drop(place);
    });
}

/// Handles the packets of the server until the connection ends. The name is the one it was told.
///
/// The reader is only borrowed. A task has room for what it was called with and for what it is moved to, and this
/// one stays as long as the player.
async fn receive(
    session: &Arc<GeyserSession>,
    downstream: &DownstreamSession,
    reader: &mut DownstreamReader,
    name: String,
) {
    let mut login = JavaLoginHandler::new(session.clone(), downstream.clone(), name);
    let configuration = Arc::new(JavaConfigHandler::new(session.clone()));
    let game = Arc::new(JavaPacketHandler::new(session.clone()));
    let own_places = Arc::new(Semaphore::new(PLACES_OF_A_PLAYER));
    loop {
        // The packet before is done, or its task waits for an answer. Either way the others don't wait for us.
        reader.let_others_go_on();
        let next = async {
            // It can make us answer, so it only gets on if it reads that
            downstream.wait_for_server().await?;
            reader.read().await
        };
        let (received, by_extension) = tokio::select! {
            received = next => (received, false),
            (state, packet) = session.network().next_from_server() => {
                if state != downstream.state_sync() {
                    tracing::debug!("The server left the state {state:?} before packet {:#x} of an extension", packet.id);
                    continue;
                }
                (Ok(packet.into()), true)
            }
        };
        // Only what waits for its turn stays compressed, and extensions want to see every packet
        let state = downstream.state_sync();
        let received = received.and_then(|packet| match packet {
            ReceivedPacket::Compressed(_)
                if state == ProtocolState::Game && !session.network().has_packet_handlers() =>
            {
                Ok(packet)
            }
            _ => packet.decompress().map(Into::into).map_err(|error| ReadError::Failed(error.to_string())),
        });
        let packet = match received {
            Ok(ReceivedPacket::Whole(packet)) if !by_extension => {
                match session.java_packet_received(downstream, packet) {
                    Some(packet) => packet.into(),
                    None => continue,
                }
            }
            Ok(packet) => packet,
            Err(ReadError::Closed) => return,
            Err(error) => {
                record(Lifecycle::DownstreamReceiveFailed);
                let end = match error {
                    ReadError::TimedOut => EndReason::ServerTimedOut,
                    ReadError::Failed(_) => EndReason::ServerError,
                    ReadError::Closed | ReadError::EndOfStream => EndReason::ServerClosed,
                };
                let (reason, cause) = match error {
                    ReadError::TimedOut => (
                        json!({"translate": "disconnect.timeout"}),
                        Some(DisconnectCause::Other("The Java server doesn't answer anymore".into())),
                    ),
                    ReadError::Failed(error) => (generic_reason(&error), Some(DisconnectCause::Other(error))),
                    ReadError::Closed | ReadError::EndOfStream => {
                        (json!({"translate": "disconnect.endOfStream"}), None)
                    }
                };
                // What the server said last may still be waiting, like why the player has to leave
                session.erosion().reset();
                let downstream = downstream.clone();
                session.execute_in_event_loop(move |session| {
                    session.telemetry().ends_because(end);
                    leave(session, &downstream, &reason, cause);
                });
                session.wait_for_event_loop().await;
                return;
            }
        };
        match (downstream.state_sync(), packet) {
            (ProtocolState::Login, ReceivedPacket::Whole(packet)) => {
                // Mojang can be asked who the player is
                reader.let_others_go_on();
                // In a box, as only a few packets need the room for it
                Box::pin(login.handle_packet(packet, reader)).await;
            }
            (state @ ProtocolState::Configuration, ReceivedPacket::Whole(packet)) => {
                if runs_on_network_thread(state, &packet) {
                    let name = packet_name(state, packet.id);
                    event_loop::translate(session, name, || configuration.handle_packet(packet.id, packet.data));
                } else {
                    let configuration = configuration.clone();
                    translate(session, state, packet, move |packet| {
                        configuration.handle_packet(packet.id, packet.data);
                    });
                }
                // The last one changes how the next packet has to be read. As in Java, Erosion can be there already,
                // and then a task can wait for its answer.
                session.wait_until_done(AnswersFrom::Server).await;
            }
            (_, packet) => {
                receive_game_packet(session, &game, packet, by_extension, reader, &own_places).await;
            }
        }
    }
}

/// Handles a packet of the game with what arrived together with it, and waits until the next one may be read
async fn receive_game_packet(
    session: &Arc<GeyserSession>,
    game: &Arc<JavaPacketHandler>,
    packet: ReceivedPacket,
    by_extension: bool,
    reader: &mut DownstreamReader,
    own_places: &Arc<Semaphore>,
) {
    // An extension wants to see each packet before the next one
    let is_alone = by_extension || session.network().has_packet_handlers();
    let (packets, last) = match packet {
        ReceivedPacket::Whole(packet) if !is_translated(&packet) => (vec![], Some(packet)),
        packet if is_alone => (vec![packet], None),
        packet => read_together(packet, reader),
    };
    let is_large = packets.iter().any(|packet| needs_place(packet.decompressed_size()));
    // With Erosion a task may wait for the next packet
    let place = if is_large && !session.erosion().is_active() {
        let own = own_places.clone().acquire_owned().await.ok();
        let place = LARGE_IN_WORK.acquire().await.ok();
        Some((own, place))
    } else {
        None
    };
    if !packets.is_empty() {
        session.translate_in_event_loop(game, packets);
    }
    if let Some(place) = place {
        give_back_when_done(session.clone(), place);
    }
    match last {
        Some(packet) => handle_game_packet(session, game, packet).await,
        None => session.wait_for_room().await,
    }
    // The packet is done, and everybody else with a large one would wait for this client as well
    reader.let_others_go_on();
    // The server gets no answer for its chunks either, as nobody reads the end of the batch. With Erosion a task may
    // wait for the next packet.
    if !session.erosion().is_active() {
        if session.upstream().read().is_full() {
            session.wait_until_done(AnswersFrom::Server).await;
        }
        // As long as `slow_client` makes a server wait at most
        let longest = LONGEST_PAUSE.saturating_sub(reader.caught_up().elapsed());
        let share = session.upstream().read().wait_for_share(longest);
        share.await;
    }
    session.wait_for_client(reader.caught_up()).await;
}

/// How many packets are translated as one task at most, and how many bytes they have before the last one
const MAX_TOGETHER: usize = 256;
const MAX_BYTES_TOGETHER: usize = 16 * 1024;

/// Whether a packet of the game only has to be translated in its turn, and the next one can be read already
fn is_translated(packet: &RawPacket) -> bool {
    !runs_on_network_thread(ProtocolState::Game, packet) && !LAST_OF_GAME.contains(&Some(packet.id))
}

/// Reads what arrived together with a packet and can be translated as one task with it. The packet after them is
/// separate if it can't be in it.
fn read_together(packet: ReceivedPacket, reader: &mut DownstreamReader) -> (Vec<ReceivedPacket>, Option<RawPacket>) {
    let mut size = packet.waiting_size();
    // In a busy world that is 200 packets for each tick, and a list that grows to that is copied again and again
    let waiting = reader.count_waiting(MAX_TOGETHER - 1, MAX_BYTES_TOGETHER.saturating_sub(size));
    let mut packets = Vec::with_capacity(1 + waiting);
    packets.push(packet);
    let mut other = None;
    while packets.len() < MAX_TOGETHER && size < MAX_BYTES_TOGETHER && other.is_none() {
        let Some(packet) = reader.read_waiting() else { break };
        size += packet.waiting_size();
        match packet {
            ReceivedPacket::Whole(packet) if !is_translated(&packet) => other = Some(packet),
            packet => packets.push(packet),
        }
    }
    (packets, other)
}

/// Handles a packet of the game after what came before it. Only what the connection needs is
/// handled at once: it has to go on while the session waits for an answer of Erosion.
pub(crate) async fn handle_game_packet(session: &GeyserSession, game: &Arc<JavaPacketHandler>, packet: RawPacket) {
    if runs_on_network_thread(ProtocolState::Game, &packet) {
        event_loop::translate(session, packet_name(ProtocolState::Game, packet.id), || game.handle_packet(packet));
        // Some packets of Erosion wait for their turn
        return session.wait_for_room().await;
    }
    let is_last = LAST_OF_GAME.contains(&Some(packet.id));
    if is_last {
        // The server doesn't answer anymore, so nothing may keep the others waiting
        session.erosion().reset();
    }
    session.translate_in_event_loop(game, vec![packet.into()]);
    if is_last {
        // The next packet may have to be read in another state
        session.wait_for_event_loop().await;
    } else {
        session.wait_for_room().await;
    }
}

fn game_id<P: 'static>() -> Option<i32> {
    MINECRAFT_CODEC.get_registry(ProtocolState::Game)?.get_clientbound_id::<P>()
}

/// The packets after which the server is done with the game
static LAST_OF_GAME: LazyLock<[Option<i32>; 3]> = LazyLock::new(|| {
    [
        game_id::<ClientboundStartConfigurationPacket>(),
        game_id::<ClientboundDisconnectPacket>(),
        game_id::<ClientboundTransferPacket>(),
    ]
});

/// Java also answers a batch of chunks at once. Here that waits until the chunks were handled, as the
/// server then sends the next ones, and all of them would wait in memory.
///
/// Ported from: `MinecraftPacket.shouldRunOnGameThread` of MCProtocolLib
static OF_THE_CONNECTION: LazyLock<[Option<i32>; 3]> = LazyLock::new(|| {
    [
        game_id::<ClientboundKeepAlivePacket>(),
        game_id::<ClientboundChunkBatchStartPacket>(),
        game_id::<ClientboundLowDiskSpaceWarningPacket>(),
    ]
});

static CUSTOM_PAYLOAD: LazyLock<[Option<i32>; 2]> = LazyLock::new(|| {
    [ProtocolState::Configuration, ProtocolState::Game]
        .map(|state| MINECRAFT_CODEC.get_registry(state)?.get_clientbound_id::<ClientboundCustomPayloadPacket>())
});

/// Java also handles at once that the player is sent away or to another server. Here that waits, or
/// they would lose what the server sent before, like the cookies for the other server.
///
/// Ported from: `MinecraftPacket.shouldRunOnGameThread` of MCProtocolLib
fn runs_on_network_thread(state: ProtocolState, packet: &RawPacket) -> bool {
    let is_game = state == ProtocolState::Game;
    if CUSTOM_PAYLOAD[usize::from(is_game)] == Some(packet.id) {
        // Java puts the other channels into the event loop later
        return read_key(&mut packet.data.clone()).is_ok_and(|channel| channel == PLUGIN_MESSAGE);
    }
    is_game && OF_THE_CONNECTION.contains(&Some(packet.id))
}

fn translate(
    session: &GeyserSession,
    state: ProtocolState,
    packet: RawPacket,
    translator: impl FnOnce(RawPacket) + Send + 'static,
) {
    session.execute_packet_in_event_loop(packet.data.len(), move |session| {
        event_loop::translate(session, packet_name(state, packet.id), || translator(packet));
    });
}

fn packet_name(state: ProtocolState, id: i32) -> &'static str {
    java_packet_name(state, id).unwrap_or("of an unknown type")
}

#[cfg(test)]
mod tests {
    #[test]
    fn erosion_is_handled_at_once_in_both_states() {
        for state in [ProtocolState::Configuration, ProtocolState::Game] {
            let id =
                MINECRAFT_CODEC.get_registry(state).unwrap().get_clientbound_id::<ClientboundCustomPayloadPacket>();
            for (channel, expected) in [(PLUGIN_MESSAGE, true), ("minecraft:brand", false)] {
                let mut data = BytesMut::new();
                ClientboundCustomPayloadPacket { channel: channel.to_owned(), data: vec![1] }.serialize(&mut data);
                assert_eq!(runs_on_network_thread(state, &RawPacket::new(id.unwrap(), data.freeze())), expected);
            }
        }
        // The same number means something else in the other state
        let keep_alive = RawPacket::new(game_id::<ClientboundKeepAlivePacket>().unwrap(), Default::default());
        assert!(runs_on_network_thread(ProtocolState::Game, &keep_alive));
        assert!(!runs_on_network_thread(ProtocolState::Configuration, &keep_alive));
    }

    use std::time::{Duration, Instant};

    use bedrock_protocol_rs::packet::{DisconnectPacket, TextPacket};
    use bytes::BytesMut;
    use geyserite_api::network::message::HandlerState;
    use geyserite_api::{
        DefineNetworkChannelsState, EventRegistrar, GeyserConnection, MessageDirection,
        SessionDefineNetworkChannelsEvent, SessionLoginEvent,
    };
    use std::sync::atomic::{AtomicBool, Ordering};

    use geyserite_protocol_java::codec::PacketCodec;
    use geyserite_protocol_java::data::EntityType;
    use geyserite_protocol_java::packets::clientbound::{
        ClientboundAddEntityPacket, ClientboundChunkBatchFinishedPacket, ClientboundLevelChunkWithLightPacket,
        ClientboundMoveEntityPosRotPacket, ClientboundPingPacket, ClientboundRemoveEntitiesPacket, EntityDelta,
        ObjectData,
    };
    use geyserite_protocol_java::packets::login::*;
    use geyserite_protocol_java::packets::serverbound::{
        ServerboundChunkBatchReceivedPacket, ServerboundClientInformationPacket, ServerboundKeepAlivePacket,
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use uuid::Uuid;

    use super::*;
    use crate::network::api::java_channel;
    use crate::session::lifecycle::SessionConnection;
    use crate::translator::text::convert_component_to_plain_text;

    /// The other end of the connection
    struct Server {
        stream: TcpStream,
        received: BytesMut,
        codec: PacketCodec,
        state: ProtocolState,
    }

    impl Server {
        /// Waits for a player and what they say first
        async fn accept(listener: &TcpListener) -> (Self, ClientIntentionPacket, ServerboundLoginHelloPacket) {
            let (stream, _) = listener.accept().await.unwrap();
            let mut server =
                Self { stream, received: BytesMut::new(), codec: PacketCodec::new(), state: ProtocolState::Handshake };
            let intention = server.expect().await;
            server.state = ProtocolState::Login;
            let hello = server.expect().await;
            (server, intention, hello)
        }

        /// The next packet, `None` if the player left
        async fn read(&mut self) -> Option<RawPacket> {
            loop {
                if let Some(packet) = self.codec.decode(&mut self.received).unwrap() {
                    return Some(packet);
                }
                let mut bytes = [0; 1024];
                let reading = tokio::time::timeout(Duration::from_secs(5), self.stream.read(&mut bytes));
                let count = match reading.await.expect("the player says nothing") {
                    // They left before they read everything
                    Err(error) if error.kind() == io::ErrorKind::ConnectionReset => 0,
                    result => result.unwrap(),
                };
                if count == 0 {
                    return None;
                }
                self.received.extend_from_slice(&bytes[..count]);
            }
        }

        async fn expect<P: MinecraftPacket + 'static>(&mut self) -> P {
            let mut packet = self.read().await.expect("the player left");
            let id = MINECRAFT_CODEC.get_registry(self.state).unwrap().get_serverbound_id::<P>();
            assert_eq!(Some(packet.id), id);
            P::deserialize(&mut packet.data).unwrap()
        }

        async fn send<P: MinecraftPacket + 'static>(&mut self, packet: &P) {
            let id = MINECRAFT_CODEC.get_registry(self.state).unwrap().get_clientbound_id::<P>().unwrap();
            let mut data = BytesMut::new();
            packet.serialize(&mut data);
            let bytes = self.codec.encode(&RawPacket::new(id, data.freeze())).unwrap();
            self.stream.write_all(&bytes).await.unwrap();
        }

        /// Lets the player in, up to the configuration of the game. The options start after that.
        async fn let_in(&mut self, options: ConnectionOptions) {
            let finished = ClientboundLoginFinishedPacket {
                profile_id: Uuid::from_u128(5),
                username: "Renamed".into(),
                properties: Vec::new(),
                session_id: Uuid::from_u128(6),
                options,
            };
            self.send(&finished).await;
            self.expect::<ServerboundLoginAcknowledgedPacket>().await;
            self.state = ProtocolState::Configuration;
            let _brand = self.read().await.unwrap();
            self.expect::<ServerboundClientInformationPacket>().await;
        }

        /// Reads until the player is gone
        async fn left(mut self) {
            while self.read().await.is_some() {}
        }
    }

    async fn player(auth_type: AuthType) -> (Arc<GeyserSession>, TcpListener) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        *session.remote_server.write() = RemoteServer {
            address: "127.0.0.1".into(),
            port: listener.local_addr().unwrap().port(),
            auth_type,
            ..Default::default()
        };
        (session, listener)
    }

    async fn joined() -> (Arc<GeyserSession>, Server) {
        let (session, listener) = player(AuthType::Offline).await;
        session.authenticate("Some Name");
        let (mut server, ..) = Server::accept(&listener).await;
        server.let_in(ConnectionOptions::default()).await;
        (session, server)
    }

    async fn ended(session: &GeyserSession) {
        let waiting = async {
            while !session.is_closed() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(5), waiting).await.expect("the session goes on");
    }

    fn kick_message(session: &GeyserSession) -> String {
        let mut sent = session.take_sent::<DisconnectPacket>();
        assert_eq!(sent.len(), 1);
        sent.remove(0).kick_message
    }

    #[tokio::test]
    async fn joins_a_server_in_offline_mode() {
        let (session, listener) = player(AuthType::Offline).await;
        session.authenticate("Some Name");
        let (mut server, intention, hello) = Server::accept(&listener).await;
        assert_eq!(intention.protocol_version, PROTOCOL_VERSION);
        assert_eq!(intention.hostname, "127.0.0.1");
        assert_eq!(intention.port, listener.local_addr().unwrap().port());
        assert!(matches!(intention.intent, HandshakeIntent::Login));
        assert_eq!(hello.username, "Some_Name");
        assert_eq!(Some(hello.profile_id), session.java_profile().map(|profile| profile.id));

        // Nothing is compressed before the server asks for it
        server.send(&ClientboundSetupCompressionPacket { threshold: 16 }).await;
        server
            .send(&ClientboundApplyOptionsPacket { options: ConnectionOptions(ConnectionOptions::COMPRESSION) })
            .await;
        server.expect::<ServerboundOptionsAppliedPacket>().await;
        server.codec.enable_compression(16);
        server.let_in(ConnectionOptions::default()).await;
        assert!(session.is_logged_in());
        assert_eq!(session.username(), "Renamed");
        assert_eq!(session.player_uuid(), Uuid::from_u128(5));
    }

    #[tokio::test]
    async fn a_player_hears_that_the_english_texts_are_downloaded() {
        let (session, _listener) = player(AuthType::Offline).await;
        for (language, is_loaded, messages) in
            [("en_US", false, 1), ("en_us", false, 1), ("en_US", true, 0), ("en_GB", false, 0), ("de_DE", false, 0)]
        {
            session.set_language_for_test(language);
            tell_about_loading(&session, is_loaded);
            let sent = session.take_sent::<TextPacket>();
            assert_eq!(sent.len(), messages, "{language} {is_loaded}");
            let expected = "Loading your locale (en_us); if this isn't already downloaded, this may take some time";
            assert!(sent.iter().all(|packet| packet.message == expected));
        }
    }

    #[tokio::test]
    async fn the_server_waits_for_the_language_of_a_player_who_can_leave_meanwhile() {
        for leaves in [false, true] {
            let (session, listener) = player(AuthType::Offline).await;
            let (loaded, loading) = tokio::sync::oneshot::channel::<()>();
            *session.language_loading.lock() = Some(tokio::spawn(async { _ = loading.await }));
            session.authenticate("Name");
            let (mut server, ..) = Server::accept(&listener).await;
            server.send(&ClientboundSetupCompressionPacket { threshold: 16 }).await;
            let options = ConnectionOptions(ConnectionOptions::COMPRESSION);
            server.send(&ClientboundApplyOptionsPacket { options }).await;
            let answer = server.expect::<ServerboundOptionsAppliedPacket>();
            let answer = tokio::time::timeout(Duration::from_millis(200), answer).await;
            assert!(answer.is_err(), "the server has an answer before the language is loaded");
            // Everything else of the session goes on
            session.wait_for_event_loop().await;

            if leaves {
                session.disconnect("bye");
                server.left().await;
                ended(&session).await;
                assert_eq!(kick_message(&session), "bye");
                assert!(!loaded.is_closed(), "it still loads");
                continue;
            }
            loaded.send(()).unwrap();
            server.expect::<ServerboundOptionsAppliedPacket>().await;
            server.codec.enable_compression(16);
            server.let_in(ConnectionOptions::default()).await;
            assert!(session.is_logged_in());
        }
    }

    /// A player whose handlers are registered by an extension while they join
    async fn player_with_handlers(
        xuid: &'static str,
        register: impl Fn(&SessionDefineNetworkChannelsEvent) + Send + Sync + 'static,
    ) -> (Arc<GeyserSession>, Server) {
        Geyser::init(Default::default(), None);
        Geyser::instance().event_bus().subscribe(move |event: &mut SessionDefineNetworkChannelsEvent| {
            // The other tests have the same event bus
            if event.connection().xuid().as_deref() == Some(xuid) {
                register(event);
            }
        });
        let (session, listener) = player(AuthType::Offline).await;
        session.set_xuid(xuid.into());
        session.authenticate("Name");
        let (server, ..) = Server::accept(&listener).await;
        (session, server)
    }

    #[tokio::test]
    async fn a_transferred_player_logs_in_like_any_other() {
        Geyser::init(Default::default(), None);
        let (set, asked) = tokio::sync::oneshot::channel();
        let set = parking_lot::Mutex::new(Some(set));
        Geyser::instance().event_bus().subscribe(move |event: &mut SessionLoginEvent| {
            // The other tests have the same event bus
            if event.connection().xuid().as_deref() == Some("transferred") {
                event.set_transferring(true);
                set.lock().take().unwrap().send(()).unwrap();
            }
        });
        let (session, listener) = player(AuthType::Offline).await;
        session.set_xuid("transferred".into());
        session.authenticate("Name");
        let (_server, intention, _) = Server::accept(&listener).await;
        asked.await.unwrap();
        assert!(matches!(intention.intent, HandshakeIntent::Login));
    }

    #[tokio::test]
    async fn extensions_can_take_and_replace_what_the_server_says() {
        let states = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let seen = states.clone();
        let (session, mut server) = player_with_handlers("extension", move |event| {
            seen.lock().push(event.state());
            if event.state() == DefineNetworkChannelsState::Authenticated {
                let disconnect = java_channel::<ClientboundLoginDisconnectPacket>("test");
                event.define_packet(&disconnect).clientbound(|_| Ok(HandlerState::Handled)).register().unwrap();
            }
        })
        .await;
        server.send(&ClientboundLoginDisconnectPacket::new(r#"{"text":"Not today"}"#.into())).await;
        server.let_in(ConnectionOptions::default()).await;
        assert!(session.is_logged_in());
        assert_eq!(*states.lock(), [DefineNetworkChannelsState::Authenticated, DefineNetworkChannelsState::LoggedIn]);

        let connection = SessionConnection::new(session.clone());
        let packet = ClientboundDisconnectPacket { reason: r#"{"text":"An extension says no"}"#.into() };
        let channel = java_channel("test");
        connection.network().send_packet(&channel, &packet, MessageDirection::Clientbound, &[]).unwrap();
        server.left().await;
        ended(&session).await;
        assert_eq!(kick_message(&session), "An extension says no");
    }

    #[tokio::test]
    async fn a_failing_handler_for_a_packet_of_the_server_ends_the_session() {
        let (session, mut server) = player_with_handlers("failing extension", |event| {
            let fail = event.define_packet(&java_channel::<ClientboundSetupCompressionPacket>("test"));
            let _ = fail.clientbound(|_| Err("boom".into())).register();
        })
        .await;
        server.send(&ClientboundSetupCompressionPacket { threshold: 16 }).await;
        server.left().await;
        ended(&session).await;
        let reason = generic_reason(&"").to_string();
        let expected = convert_component_to_plain_text(&reason, &session.locale());
        // Without the texts of the game it is only the key
        assert!(kick_message(&session).starts_with(&expected));
    }

    #[tokio::test]
    async fn a_server_that_breaks_the_protocol_loses_the_player() {
        let (session, listener) = player(AuthType::Offline).await;
        session.authenticate("Name");
        let (mut server, ..) = Server::accept(&listener).await;
        // There is no key for it
        server.send(&ClientboundApplyOptionsPacket { options: ConnectionOptions(ConnectionOptions::ENCRYPTION) }).await;
        server.left().await;
        ended(&session).await;
        assert!(kick_message(&session).contains("the server sent something invalid during the login"));
    }

    #[tokio::test]
    async fn an_offline_player_cannot_join_a_server_in_online_mode() {
        for (auth_type, message) in [
            (AuthType::Offline, "geyser.network.remote.authentication_type_mismatch"),
            (AuthType::Floodgate, "geyser.network.remote.floodgate_login_error"),
        ] {
            let (session, listener) = player(AuthType::Offline).await;
            session.authenticate("Name");
            let (mut server, ..) = Server::accept(&listener).await;
            session.remote_server.write().auth_type = auth_type;
            let key = ClientboundKeyPacket {
                salt: 1,
                server_id: String::new(),
                public_key: [9; 32],
                should_authenticate: true,
            };
            server.send(&key).await;
            server.left().await;
            ended(&session).await;
            assert_eq!(kick_message(&session), session.translate(message));
        }
    }

    #[tokio::test]
    async fn a_player_hears_that_the_server_is_offline() {
        let (session, listener) = player(AuthType::Offline).await;
        drop(listener);
        session.authenticate("Name");
        ended(&session).await;
        assert_eq!(kick_message(&session), session.translate("geyser.network.remote.server_offline"));
    }

    #[tokio::test]
    async fn a_player_hears_why_the_server_kicked_them() {
        let (session, listener) = player(AuthType::Offline).await;
        session.authenticate("Name");
        let (mut server, ..) = Server::accept(&listener).await;
        server.send(&ClientboundLoginDisconnectPacket::new(r#"{"text":"Not today"}"#.into())).await;
        server.left().await;
        ended(&session).await;
        assert_eq!(kick_message(&session), "Not today");

        let (session, mut server) = joined().await;
        server.send(&ClientboundDisconnectPacket { reason: r#"{"text":"Enough"}"#.into() }).await;
        server.left().await;
        ended(&session).await;
        assert_eq!(kick_message(&session), "Enough");
    }

    /// Whether a keep alive packet is answered soon
    async fn answers(server: &mut Server, id: i64) -> bool {
        server.send(&ClientboundKeepAlivePacket { id }).await;
        next_answer(server, Duration::from_secs(2)).await == Some(id)
    }

    async fn next_answer(server: &mut Server, longest: Duration) -> Option<i64> {
        let keep_alive =
            MINECRAFT_CODEC.get_registry(server.state).unwrap().get_serverbound_id::<ServerboundKeepAlivePacket>();
        let answer = async {
            loop {
                let mut packet = server.read().await.expect("the player left");
                if Some(packet.id) == keep_alive {
                    return ServerboundKeepAlivePacket::deserialize(&mut packet.data).unwrap().id;
                }
            }
        };
        tokio::time::timeout(longest, answer).await.ok()
    }

    /// With one thread nobody answers while what the slow client gets is compressed, which can take seconds here
    #[tokio::test(flavor = "multi_thread", worker_threads = 3)]
    async fn others_get_large_packets_while_a_slow_client_holds_up_its_server() {
        let _alone = downstream::LARGE_PACKETS_IN_TESTS.lock().await;
        let (slow, mut its_server) = joined().await;
        let (other, mut other_server) = joined().await;
        for (session, server) in [(&slow, &mut its_server), (&other, &mut other_server)] {
            session.downstream().read().as_ref().unwrap().set_state_sync(ProtocolState::Game);
            server.state = ProtocolState::Game;
            assert!(answers(server, 1).await);
        }
        // Nobody answers this connection
        for number in 0..50 {
            assert!(slow.upstream().read().send(crate::network::outbox::noise(number, 100_000)));
        }
        // More than a normal packet has, and nobody knows what it is
        let large = PacketCodec::new().encode(&RawPacket::new(5000, vec![0; 1_500_000].into())).unwrap();
        its_server.stream.write_all(&large).await.unwrap();
        assert!(!answers(&mut its_server, 2).await, "it does not wait for the client");
        other_server.stream.write_all(&large).await.unwrap();
        assert!(answers(&mut other_server, 3).await, "it waits for the client of somebody else");
        assert!(!slow.is_closed() && !other.is_closed());
    }

    /// A player whose tasks wait for their turn, as in the game
    async fn playing(compression: Option<i32>) -> (Arc<GeyserSession>, Server) {
        let (session, listener) = player(AuthType::Offline).await;
        session.authenticate("Some Name");
        let (mut server, ..) = Server::accept(&listener).await;
        if let Some(threshold) = compression {
            server.send(&ClientboundSetupCompressionPacket { threshold }).await;
            server
                .send(&ClientboundApplyOptionsPacket { options: ConnectionOptions(ConnectionOptions::COMPRESSION) })
                .await;
            server.expect::<ServerboundOptionsAppliedPacket>().await;
            server.codec.enable_compression(threshold);
        }
        server.let_in(ConnectionOptions::default()).await;
        session.start_event_loop();
        session.downstream().read().as_ref().unwrap().set_state_sync(ProtocolState::Game);
        server.state = ProtocolState::Game;
        assert!(answers(&mut server, 1).await);
        (session, server)
    }

    /// Waits until the server hears that a batch of chunks was handled, which is after everything before it
    async fn is_translated_within(server: &mut Server, longest: Duration) -> bool {
        server.send(&ClientboundChunkBatchFinishedPacket { batch_size: 1 }).await;
        let received = game_serverbound_id::<ServerboundChunkBatchReceivedPacket>();
        let answer = async { while server.read().await.expect("the player left").id != received {} };
        tokio::time::timeout(longest, answer).await.is_ok()
    }

    fn game_serverbound_id<P: 'static>() -> i32 {
        MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap().get_serverbound_id::<P>().unwrap()
    }

    #[tokio::test]
    async fn a_large_packet_waits_for_a_place_but_the_player_does_not() {
        let _alone = downstream::LARGE_PACKETS_IN_TESTS.lock().await;
        let (session, mut server) = playing(None).await;
        // Nobody knows what it is
        let large = PacketCodec::new().encode(&RawPacket::new(5000, vec![0; 20_000].into())).unwrap();

        // Other tests can have some for a moment
        let places = LARGE_IN_WORK.acquire_many(PLACES as u32).await.unwrap();
        server.stream.write_all(&large).await.unwrap();
        assert!(!is_translated_within(&mut server, Duration::from_millis(300)).await, "it does not wait for a place");
        let turn = tokio::time::timeout(Duration::from_secs(1), session.wait_for_event_loop());
        turn.await.expect("what the client does waits for the place as well");
        drop(places);
        assert!(is_translated_within(&mut server, Duration::from_secs(2)).await);

        // Everybody gives theirs back
        for _ in 0..2 * PLACES {
            server.stream.write_all(&large).await.unwrap();
        }
        assert!(is_translated_within(&mut server, Duration::from_secs(5)).await);
        assert!(!session.is_closed());
        let _all =
            tokio::time::timeout(Duration::from_secs(5), LARGE_IN_WORK.acquire_many(PLACES as u32)).await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 3)]
    async fn who_is_stuck_does_not_keep_the_place() {
        static PLACE: Semaphore = Semaphore::const_new(1);
        let (session, _server) = playing(None).await;
        let (free, stuck) = std::sync::mpsc::channel::<()>();
        session.execute_in_event_loop(move |_| _ = stuck.recv());
        let started = Instant::now();
        give_back_when_done(session.clone(), PLACE.acquire().await.unwrap());
        let _next = tokio::time::timeout(3 * LONGEST_IN_WORK, PLACE.acquire()).await.expect("it is kept");
        assert!(started.elapsed() >= LONGEST_IN_WORK);
        drop(free);
    }

    /// A connection in the game of which the test reads the packets
    async fn receiving() -> (Arc<GeyserSession>, Arc<JavaPacketHandler>, DownstreamReader, TcpStream) {
        let (session, listener) = player(AuthType::Offline).await;
        let address = listener.local_addr().unwrap();
        let (connection, server) = tokio::join!(DownstreamSession::connect(address, None), listener.accept());
        let (downstream, reader) = connection.unwrap();
        session.set_downstream(downstream);
        session.start_event_loop();
        let game = Arc::new(JavaPacketHandler::new(session.clone()));
        (session, game, reader, server.unwrap().0)
    }

    #[tokio::test]
    async fn who_is_busy_is_not_behind_the_server() {
        let (session, game, mut reader, mut server) = receiving().await;
        let small = PacketCodec::new().encode(&RawPacket::new(5000, vec![0; 10].into())).unwrap();
        let places = Arc::new(Semaphore::new(PLACES_OF_A_PLAYER));
        let start = reader.caught_up();
        while start.elapsed() < Duration::from_millis(2500) {
            let sending = async {
                tokio::time::sleep(Duration::from_millis(50)).await;
                server.write_all(&small).await.unwrap();
            };
            let (packet, ()) = tokio::join!(reader.read(), sending);
            // So much waits that nothing is read until it is done
            let is_done = Arc::new(AtomicBool::new(false));
            let done = is_done.clone();
            session.execute_packet_in_event_loop(100_000, move |_| {
                std::thread::sleep(Duration::from_millis(10));
                done.store(true, Ordering::Relaxed);
            });
            receive_game_packet(&session, &game, packet.unwrap(), false, &mut reader, &places).await;
            assert!(is_done.load(Ordering::Relaxed), "it reads on");
        }
        assert!(reader.caught_up() > start);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 3)]
    async fn nobody_has_many_places() {
        // Another test has the places of everybody for a while
        let _alone = downstream::LARGE_PACKETS_IN_TESTS.lock().await;
        let (session, game, mut reader, _server) = receiving().await;
        let (free, stuck) = std::sync::mpsc::channel::<()>();
        session.execute_in_event_loop(move |_| _ = stuck.recv());
        let places = Arc::new(Semaphore::new(PLACES_OF_A_PLAYER));
        let mut large = async || {
            let packet = RawPacket::new(5000, vec![0; 5000].into()).into();
            let receive = receive_game_packet(&session, &game, packet, false, &mut reader, &places);
            tokio::time::timeout(LONGEST_IN_WORK / 2, receive).await.is_ok()
        };
        for _ in 0..PLACES_OF_A_PLAYER {
            assert!(large().await);
        }
        assert!(!large().await, "it has enough already");
        drop(free);
        assert!(large().await);
    }

    #[tokio::test]
    async fn a_chunk_that_cannot_be_decompressed_ends_the_connection_in_its_turn() {
        let (session, mut server) = playing(Some(256)).await;
        let chunk = game_id::<ClientboundLevelChunkWithLightPacket>().unwrap();
        let mut broken = server.codec.encode(&RawPacket::new(chunk, vec![7; 50_000].into())).unwrap().to_vec();
        *broken.last_mut().unwrap() ^= 1;
        let order = Arc::new(parking_lot::Mutex::new(vec![]));
        let (before, after) = (order.clone(), order.clone());
        session.execute_in_event_loop(move |session| before.lock().push(session.is_closed()));
        server.stream.write_all(&broken).await.unwrap();
        ended(&session).await;
        session.execute_in_event_loop(move |session| after.lock().push(session.is_closed()));
        session.wait_for_event_loop().await;
        assert_eq!(*order.lock(), [false, true]);
        let expected = convert_component_to_plain_text(&generic_reason(&"").to_string(), &session.locale());
        assert!(kick_message(&session).starts_with(&expected));
    }

    #[tokio::test]
    async fn the_next_chunks_come_after_these_are_handled() {
        let (session, _listener) = player(AuthType::Offline).await;
        session.start_event_loop();
        let game = Arc::new(JavaPacketHandler::new(session.clone()));
        let batch_finished = RawPacket::new(game_id::<ClientboundChunkBatchFinishedPacket>().unwrap(), vec![1].into());
        // It has to wait, as there is only one thread
        session.execute_in_event_loop(|session| {
            assert!(session.sent_java_packets.lock().is_empty());
            session.set_world_name("a chunk".into());
        });
        handle_game_packet(&session, &game, batch_finished).await;
        assert!(session.sent_java_packets.lock().is_empty());
        session.wait_for_event_loop().await;
        assert_eq!(session.world_name(), "a chunk");
        assert_eq!(session.sent_java_packets.lock().len(), 1);
    }

    /// The same world for a player whose server sends every packet on its own or all of them at once.
    /// Returns what the client and the server got.
    async fn played(together: bool) -> (Vec<bytes::Bytes>, Vec<(i32, bytes::Bytes)>) {
        let (session, mut server) = joined().await;
        session.start_event_loop();
        session.downstream().read().as_ref().unwrap().set_state_sync(ProtocolState::Game);
        session.take_sent::<DisconnectPacket>();
        server.state = ProtocolState::Game;

        let mut frames = Vec::new();
        let mut add = |server: &mut Server, packet: RawPacket| frames.push(server.codec.encode(&packet).unwrap());
        add(&mut server, in_game(&zombie(5)));
        for step in 0..600i16 {
            // Too far away for the ticks to move it
            add(
                &mut server,
                in_game(&ClientboundMoveEntityPosRotPacket {
                    entity_id: 5,
                    delta: EntityDelta::Move([step, 7, -step]),
                    yaw: f32::from(step % 180),
                    pitch: 0.0,
                    on_ground: step % 3 == 0,
                }),
            );
            match step {
                // Can't be read, which must not stop the ones after it
                100 => add(
                    &mut server,
                    RawPacket::new(game_id::<ClientboundMoveEntityPosRotPacket>().unwrap(), vec![5].into()),
                ),
                // Is answered at once
                200 => add(&mut server, in_game(&ClientboundKeepAlivePacket { id: 77 })),
                // More than is taken together
                300 => add(
                    &mut server,
                    in_game(&ClientboundCustomPayloadPacket { channel: "a:b".into(), data: vec![1; 40_000] }),
                ),
                400 => add(&mut server, in_game(&ClientboundRemoveEntitiesPacket { entity_ids: vec![5] })),
                401 => add(&mut server, in_game(&zombie(5))),
                _ => {}
            }
        }
        add(&mut server, in_game(&ClientboundStartConfigurationPacket));
        // Has to be read in the other state
        let ping = ClientboundPingPacket { id: 88 };
        let id = MINECRAFT_CODEC
            .get_registry(ProtocolState::Configuration)
            .unwrap()
            .get_clientbound_id::<ClientboundPingPacket>();
        add(&mut server, RawPacket::new(id.unwrap(), written(&ping)));

        if together {
            server.stream.write_all(&frames.concat()).await.unwrap();
        } else {
            for frame in frames {
                server.stream.write_all(&frame).await.unwrap();
                tokio::time::sleep(Duration::from_micros(100)).await;
            }
        }
        let mut answers = Vec::new();
        while !answers.iter().any(|(_, data): &(i32, bytes::Bytes)| data[..] == 88i32.to_be_bytes()) {
            let packet = server.read().await.expect("the player left");
            answers.push((packet.id, packet.data));
        }
        session.wait_for_event_loop().await;
        assert!(!session.is_closed());
        let sent = session.sent_packets.lock().clone();
        (sent, answers)
    }

    fn written<P: MinecraftPacket>(packet: &P) -> bytes::Bytes {
        let mut data = BytesMut::new();
        packet.serialize(&mut data);
        data.freeze()
    }

    fn in_game<P: MinecraftPacket + 'static>(packet: &P) -> RawPacket {
        RawPacket::new(game_id::<P>().unwrap(), written(packet))
    }

    fn zombie(entity_id: i32) -> ClientboundAddEntityPacket {
        ClientboundAddEntityPacket {
            entity_id,
            uuid: Uuid::from_u128(9),
            entity_type: EntityType::Zombie as i32,
            x: 900.0,
            y: 65.0,
            z: 900.0,
            velocity_x: 0.0,
            velocity_y: 0.0,
            velocity_z: 0.0,
            pitch: 0.0,
            yaw: 0.0,
            head_yaw: 0.0,
            data: ObjectData::None,
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn packets_that_arrive_together_do_what_single_ones_do() {
        let (single, single_answers) = played(false).await;
        let (together, together_answers) = played(true).await;
        // Two spawns, a removal and the moves before and after it
        assert!(single.len() > 600, "only {} packets", single.len());
        assert!(single == together, "the client got something else");
        let sorted = |mut answers: Vec<(i32, bytes::Bytes)>| {
            // The answer to a keep alive packet doesn't wait for the others
            answers.sort();
            answers
        };
        assert_eq!(sorted(single_answers), sorted(together_answers));
    }

    #[tokio::test]
    async fn the_session_ends_with_the_connection() {
        let (session, server) = joined().await;
        drop(server);
        ended(&session).await;
        assert!(!session.is_logged_in());
        assert_eq!(session.take_sent::<DisconnectPacket>().len(), 1);
    }

    #[tokio::test]
    async fn the_player_leaves_the_server_with_the_session() {
        let (session, server) = joined().await;
        session.disconnect("violation");
        assert!(session.is_closed());
        server.left().await;
        assert_eq!(kick_message(&session), "violation");
    }

    #[tokio::test]
    async fn a_player_who_is_gone_does_not_join() {
        let (session, listener) = player(AuthType::Offline).await;
        session.authenticate("Name");
        // Connecting didn't start yet, because there is only one thread
        session.disconnect("bye");
        let (mut stream, _) = listener.accept().await.unwrap();
        assert_eq!(stream.read(&mut [0; 64]).await.unwrap(), 0);
        assert_eq!(kick_message(&session), "bye");
    }

    #[tokio::test]
    async fn the_task_of_a_connection_has_its_reader_once() {
        let (session, _listener) = player(AuthType::Offline).await;
        let (connection, reader) = (size_of_val(&run_connection(session)), size_of::<DownstreamReader>());
        assert!(connection < 2 * reader + 512, "{connection} bytes with a reader of {reader}");
    }

    #[tokio::test]
    async fn waiting_for_the_connection_needs_no_room_for_it() {
        let (session, _listener) = player(AuthType::Offline).await;
        let (waiting, connection) = (size_of_val(&run(session.clone())), size_of_val(&run_connection(session)));
        assert!(waiting <= 64, "{waiting} of {connection} bytes");
    }

    #[tokio::test]
    async fn a_failure_inside_ends_both_connections() {
        let (session, listener) = player(AuthType::Offline).await;
        let watching = watch(
            session.clone(),
            tokio::spawn({
                let session = session.clone();
                async move {
                    let server = session.remote_server();
                    let (downstream, _reader) = connect(&session, &server).await.unwrap();
                    session.set_downstream(downstream);
                    panic!("a mistake");
                }
            }),
        );
        let (accepted, ()) = tokio::join!(listener.accept(), watching);
        let (mut stream, _) = accepted.unwrap();
        assert!(session.is_closed());
        assert_eq!(stream.read(&mut [0; 64]).await.unwrap(), 0);
    }
}
