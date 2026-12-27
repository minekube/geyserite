//! One client's WebRTC connection and the message channel a session uses it through.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/NetherNetChannel.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/NetherNetChannel.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/NetherNetChildChannel.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/NetherNetChildChannel.java

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use bytes::Bytes;
use str0m::channel::ChannelId;
use sctp_proto::TransportStats as SctpStats;
use str0m::{Event, IceConnectionState, Input, Output};
use tokio::sync::{mpsc, watch, Mutex};
use tracing::debug;

use super::address::{AddressSource, SourcedAddress};
use super::framing::{next_segment, segment_count, BrokenFraming, MessageAssembler};
#[cfg(feature = "test-utils")]
use super::identity::IdentityPublicKey;
use super::identity::TransportIdentityBinding;
use super::mux::{Datagram, Route};
use super::transport::{Link, Wire};
use super::{
    MAX_QUEUED_BYTES, MAX_SEGMENTS, MAX_SEGMENT_PAYLOAD, MAX_UNREAD_BYTES, RELIABLE_CHANNEL_LABEL, UNREAD_PATIENCE,
    UNRELIABLE_CHANNEL_LABEL,
};
use crate::network::traffic::Traffic;
use crate::network::{Connection, ConnectionError, DisconnectReason};

/// How long a closing connection waits until the client has everything, such as the reason it is
/// disconnected for.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the goodbye itself may take after that.
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(1);
/// How long closing holds its caller up. The connection keeps draining on its own.
const CLOSE_WAIT: Duration = Duration::from_millis(500);

/// Charged per unread message on top of its bytes, or tiny ones would cost a client nothing.
const MESSAGE_OVERHEAD: usize = 64;

/// What the transport gets at once, as it never gives back the room for what it has queued.
///
/// It sends no more than that in a round trip, so it is what [`FASTEST`] sends in one, within bounds.
const LEAST_HANDED_OVER: usize = 32 * 1024;
const MOST_HANDED_OVER: usize = 256 * 1024;
/// While nobody knows how long a round trip takes.
const FIRST_HANDED_OVER: usize = 128 * 1024;
/// Bytes per second.
const FASTEST: f64 = 2_500_000.0;

const TIMED_OUT: &str = "timed out";

/// How often to look at the limit for messages of all clients that are not complete, if this one has any.
const UNFINISHED_INTERVAL: Duration = Duration::from_millis(100);

/// How far a join got before it failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JoinProgress {
    /// ICE found no path.
    None,
    /// This side's checks came back, but the transport never came up.
    IceConnected,
    /// The transport came up, but the data channels never opened.
    PeerConnected,
}

/// A client whose offer was answered, but that never got connected.
#[derive(Debug)]
pub struct JoinFailure {
    /// The name in the client's token. It may be made up.
    pub player: Option<String>,
    /// Where the client signaled from.
    pub client: SocketAddr,
    reason: &'static str,
    progress: JoinProgress,
    port: u16,
    /// Whether clients only reach the port through PROXY protocol relays.
    relayed: bool,
}

impl JoinFailure {
    /// Whether the client simply took too long.
    pub(in crate::network) fn timed_out(&self) -> bool {
        self.reason == TIMED_OUT
    }

    /// How far the client got and what ended it, for whoever debugs it.
    pub fn detail(&self) -> String {
        let after = match self.progress {
            JoinProgress::None => "",
            JoinProgress::IceConnected => ", after ICE connected",
            JoinProgress::PeerConnected => ", after the peer connected",
        };
        format!("{}{after}", self.reason)
    }

    /// What an operator can do about it, for a player to be called `who`.
    pub fn message(&self, who: &str) -> String {
        match self.progress {
            JoinProgress::PeerConnected => format!(
                "{who} reached this server over NetherNet, but the connection did not finish setting up."
            ),
            JoinProgress::IceConnected => format!(
                "{who} could not connect over NetherNet: their device answered this server, but the connection \
                 stalled after that. A firewall or a hosting provider's DDoS filter may be dropping other packets \
                 their device sends {}.",
                if self.relayed {
                    "through the PROXY protocol relays".to_owned()
                } else {
                    format!("to UDP port {}", self.port)
                }
            ),
            JoinProgress::None if self.relayed => format!(
                "{who} could not connect over NetherNet: nothing arrived through the PROXY protocol relays this server \
                 advertises. Each relay has to forward to UDP port {} and be listed.",
                self.port
            ),
            JoinProgress::None => format!(
                "{who} could not connect over NetherNet: no network path to this server was found. Their device \
                 needs to reach UDP port {} on one of the addresses this server advertises.",
                self.port
            ),
        }
    }
}

/// How a connection is doing. The path, the round trip and the SCTP association are as of about a second ago.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetherNetStats {
    pub sctp: SctpStats,
    /// How this side and the client were found, such as `host -> srflx`.
    pub path: String,
    /// Unknown until the first check of the selected path came back.
    pub round_trip: Option<Duration>,
    /// What waits for the client to acknowledge it, or to be sent at all.
    pub queued_to_send: usize,
    /// What arrived and was not read yet.
    pub unread: usize,
    /// What went over UDP up to now, with everything WebRTC adds.
    pub datagrams_sent: u64,
    pub bytes_sent: u64,
    pub datagrams_received: u64,
    pub bytes_received: u64,
}

/// What the transport reports now and then.
#[derive(Default)]
struct Measured {
    sctp: SctpStats,
    path: String,
    round_trip: Option<Duration>,
}

enum Command {
    /// Goes out on the reliable channel, as every batch does.
    Send(Bytes),
    Close,
}

/// What a connection's task and its channel both see.
#[derive(Default)]
struct Shared {
    closed: AtomicBool,
    reason: OnceLock<DisconnectReason>,
    /// Bytes handed over to the task, bytes that wait there, and bytes on their way to the client.
    handed_over: AtomicUsize,
    waiting: AtomicUsize,
    in_transport: AtomicUsize,
    /// Bytes received that nobody has read yet.
    unread: AtomicUsize,
    /// Set once, when ICE found a direct path after one through the client's TURN relay.
    moved: OnceLock<SourcedAddress>,
    measured: std::sync::Mutex<Measured>,
    traffic: Arc<Traffic>,
}

impl Shared {
    /// Bytes the client has not confirmed.
    fn held(&self) -> usize {
        // In the order they move, so that none are missed
        [&self.handed_over, &self.waiting, &self.in_transport].iter().map(|bytes| bytes.load(Ordering::Acquire)).sum()
    }

    fn end(&self, reason: DisconnectReason) {
        let _ = self.reason.set(reason);
        self.closed.store(true, Ordering::Release);
    }
}

/// The message channel of a connected client.
pub(in crate::network) struct NetherNetChannel {
    signaled: SourcedAddress,
    reported: SourcedAddress,
    commands: small_queue::Sender<Command>,
    messages: Mutex<small_queue::Receiver<Bytes>>,
    shared: Arc<Shared>,
    /// Becomes true once the task is done.
    done: watch::Receiver<bool>,
    binding: Arc<TransportIdentityBinding>,
    ticket: Option<Arc<str>>,
}

impl NetherNetChannel {
    /// A channel of the player with this key. What is sent goes nowhere.
    #[cfg(feature = "test-utils")]
    pub fn for_test(player: Option<IdentityPublicKey>) -> Self {
        let (commands, mut sent) = small_queue::unbounded();
        tokio::spawn(async move { while sent.recv().await.is_some() {} });
        Self {
            signaled: SourcedAddress::unknown(),
            reported: SourcedAddress::unknown(),
            commands,
            messages: Mutex::new(small_queue::unbounded().1),
            shared: Arc::default(),
            done: watch::channel(true).1,
            binding: Arc::new(TransportIdentityBinding::new(move |key| Some(*key) == player)),
            ticket: None,
        }
    }

    #[cfg(feature = "test-utils")]
    pub fn is_login_pending(&self) -> bool {
        self.binding.is_pending()
    }

    /// What an external provider calls this join.
    pub fn ticket(&self) -> Option<&Arc<str>> {
        self.ticket.as_ref()
    }

    /// Where signaling met the client.
    pub fn signaled(&self) -> SourcedAddress {
        self.signaled
    }

    /// Where the client counts as being.
    pub fn reported(&self) -> &SourcedAddress {
        self.shared.moved.get().unwrap_or(&self.reported)
    }

    pub fn stats(&self) -> NetherNetStats {
        let shared = &self.shared;
        let measured = shared.measured.lock().unwrap_or_else(PoisonError::into_inner);
        let (sent, received) = (shared.traffic.sent.read(), shared.traffic.received.read());
        NetherNetStats {
            sctp: measured.sctp,
            path: measured.path.clone(),
            round_trip: measured.round_trip,
            queued_to_send: shared.held(),
            unread: shared.unread.load(Ordering::Acquire),
            datagrams_sent: sent.packets,
            bytes_sent: sent.bytes,
            datagrams_received: received.packets,
            bytes_received: received.bytes,
        }
    }

    /// How many bytes arrived and were not read yet.
    pub fn unread_bytes(&self) -> usize {
        self.shared.unread.load(Ordering::Acquire)
    }

    /// How many bytes wait to be sent for the first time, without those on their way to the client.
    pub fn unsent_bytes(&self) -> usize {
        // In the order they move, so that none are missed
        self.shared.handed_over.load(Ordering::Acquire) + self.shared.waiting.load(Ordering::Acquire)
    }

    /// How many bytes are on their way to the client.
    pub fn unacknowledged_bytes(&self) -> usize {
        self.shared.in_transport.load(Ordering::Acquire)
    }

    /// The largest message that can be sent, in bytes.
    pub fn max_message_size(&self) -> usize {
        MAX_SEGMENTS * MAX_SEGMENT_PAYLOAD
    }

    pub fn is_closed(&self) -> bool {
        self.shared.closed.load(Ordering::Acquire)
    }

    /// Whether the connection ended and everything that arrived before that was read.
    pub fn is_exhausted(&self) -> bool {
        self.is_closed() && self.shared.unread.load(Ordering::Acquire) == 0
    }

    /// Why the connection ended, or `None` while it lives and when this side closed it.
    pub fn disconnect_reason(&self) -> Option<DisconnectReason> {
        self.shared.reason.get().copied()
    }

    /// Checks the login chain's key against the identity that opened this transport, once.
    pub fn verify_login_key(&self, identity_public_key: &str) -> Result<(), &'static str> {
        self.binding.mismatch(identity_public_key)
    }

    /// Lets a player in that a trusted proxy vouches for, once.
    pub fn accept_forwarded_identity(&self) -> Result<(), &'static str> {
        self.binding.accept_forwarded_identity()
    }

    /// Queues a message on the reliable channel. Never waits: SCTP paces what is sent, and a client
    /// that falls too far behind is given up.
    pub fn send(&self, message: Bytes) -> Result<(), ConnectionError> {
        if self.is_closed() {
            return Err(ConnectionError::Closed);
        }
        if segment_count(message.len()).is_none() {
            return Err(ConnectionError::InvalidPacket(format!(
                "a message of {} bytes does not fit the segments NetherNet can number",
                message.len()
            )));
        }
        let shared = &self.shared;
        let queued = shared.held();
        if queued + message.len() > MAX_QUEUED_BYTES {
            shared.end(DisconnectReason::QueueTooLong);
            let _ = self.commands.send(Command::Close);
            return Err(ConnectionError::Closed);
        }
        shared.handed_over.fetch_add(message.len(), Ordering::AcqRel);
        self.commands
            .send(Command::Send(message))
            .map_err(|_| ConnectionError::Closed)
    }

    /// The next message, or `None` once the connection has ended.
    pub async fn recv(&self) -> Option<Bytes> {
        let message = self.messages.lock().await.recv().await?;
        self.shared.unread.fetch_sub(message.len() + MESSAGE_OVERHEAD, Ordering::AcqRel);
        Some(message)
    }

    /// Closes the connection once the client has what was sent.
    pub async fn close(&self) {
        self.shared.closed.store(true, Ordering::Release);
        let _ = self.commands.send(Command::Close);
        let mut done = self.done.clone();
        let _ = tokio::time::timeout(CLOSE_WAIT, done.wait_for(|done| *done)).await;
    }
}

/// An open data channel and what has arrived of its next message.
struct DataChannel {
    id: ChannelId,
    assembler: MessageAssembler,
}

/// Why the task stops, without a reason when this side wanted it to.
struct Ended(Option<DisconnectReason>);

/// What comes with a client an external provider sent.
pub(in crate::network) struct Ticket {
    pub id: Arc<str>,
    /// The player has to have logged in by then.
    pub expires: Instant,
    /// Called with the client's address once both data channels are open.
    pub on_open: Box<dyn FnOnce(SocketAddr) + Send>,
}

/// Who joins, and what signaling knows about them.
pub(in crate::network) struct Joining {
    /// The name in the client's token, if there is one.
    pub player: Option<String>,
    /// Decides whose login this connection may carry.
    pub binding: TransportIdentityBinding,
    pub signaled: SourcedAddress,
    /// Report the address a signaling proxy declared rather than where the traffic comes from.
    pub prefer_proxied: bool,
    /// The kinds of the candidates this side checks, by where they point.
    pub candidates: HashMap<SocketAddr, String>,
    /// What the client says are its TURN relays.
    pub turn_relays: Vec<SocketAddr>,
    /// How long the client has until both data channels are open.
    pub handshake_timeout: Duration,
    pub ticket: Option<Ticket>,
}

/// Finished messages that the transport does not have yet, in order.
#[derive(Default)]
struct Waiting {
    /// The first one may have lost some segments already.
    messages: VecDeque<Bytes>,
    bytes: usize,
}

impl Waiting {
    fn push(&mut self, message: Bytes) {
        if !message.is_empty() {
            self.bytes += message.len();
            self.messages.push_back(message);
        }
    }

    fn next_segment(&mut self) -> Option<Vec<u8>> {
        let message = self.messages.front_mut()?;
        let before = message.len();
        let segment = next_segment(message);
        self.bytes -= before - message.len();
        if message.is_empty() {
            self.messages.pop_front();
        }
        if self.messages.is_empty() {
            // A join needs far more room than the game after it
            self.messages = VecDeque::new();
        }
        segment
    }
}

/// How much of what waits the transport may hold for a client this far away.
fn handed_over_at_most(round_trip: Option<Duration>) -> usize {
    let Some(round_trip) = round_trip else { return FIRST_HANDED_OVER };
    ((round_trip.as_secs_f64() * FASTEST) as usize).clamp(LEAST_HANDED_OVER, MOST_HANDED_OVER)
}

/// The task that runs one client's connection.
pub(in crate::network) struct Peer {
    wire: Wire,
    commands: small_queue::Receiver<Command>,
    waiting: Waiting,
    /// How much of it the transport takes at once.
    handed_over_at_most: usize,
    /// Whether to look at the SCTP association again, which the transport doesn't show.
    observes_sctp: bool,
    messages: small_queue::Sender<Bytes>,
    shared: Arc<Shared>,
    /// Handed out once the client is connected.
    channel: Option<NetherNetChannel>,
    accepted: mpsc::Sender<Connection>,
    reliable: Option<DataChannel>,
    unreliable: Option<DataChannel>,
    /// Where the transport last sent to, which is the pair ICE selected.
    selected: Option<SocketAddr>,
    signaled: SourcedAddress,
    prefer_proxied: bool,
    candidates: HashMap<SocketAddr, String>,
    turn_relays: Vec<SocketAddr>,
    player: Option<String>,
    handshake_timeout: Duration,
    binding: Arc<TransportIdentityBinding>,
    ticket: Option<Ticket>,
    /// Where the client's traffic came from when it connected, or since it moved off its TURN relay.
    media: Option<SourcedAddress>,
    progress: JoinProgress,
    /// Since when nothing is taken, because too much is unread
    refuses_since: Option<Instant>,
    /// What this client has of the limit for messages that are not complete
    unfinished: rak_rs::UnfinishedShare,
    done: watch::Sender<bool>,
}

impl Peer {
    pub fn new(
        link: Link,
        route: Route,
        datagrams: small_queue::Receiver<Datagram>,
        local: Vec<SocketAddr>,
        joining: Joining,
        accepted: mpsc::Sender<Connection>,
    ) -> Box<Self> {
        let (command_sender, commands) = small_queue::unbounded();
        let (messages, message_receiver) = small_queue::unbounded();
        let (done, done_receiver) = watch::channel(false);
        let shared = Arc::<Shared>::default();
        let binding = Arc::new(joining.binding);
        let channel = NetherNetChannel {
            signaled: joining.signaled,
            reported: joining.signaled, // replaced with the selected pair before anyone sees it
            commands: command_sender,
            messages: Mutex::new(message_receiver),
            shared: shared.clone(),
            done: done_receiver,
            binding: binding.clone(),
            ticket: joining.ticket.as_ref().map(|ticket| ticket.id.clone()),
        };
        // The state of WebRTC is so big that a task would hold several copies of it
        Box::new(Self {
            wire: Wire::new(link, route, datagrams, local, shared.traffic.clone()),
            commands,
            waiting: Waiting::default(),
            handed_over_at_most: FIRST_HANDED_OVER,
            observes_sctp: true,
            messages,
            shared,
            channel: Some(channel),
            accepted,
            reliable: None,
            unreliable: None,
            selected: None,
            signaled: joining.signaled,
            prefer_proxied: joining.prefer_proxied,
            candidates: joining.candidates,
            turn_relays: joining.turn_relays,
            player: joining.player,
            handshake_timeout: joining.handshake_timeout,
            binding,
            ticket: joining.ticket,
            media: None,
            progress: JoinProgress::None,
            refuses_since: None,
            unfinished: rak_rs::UnfinishedShare::default(),
            done,
        })
    }

    /// Runs the connection to its end. Returns how far it got if the client never got connected.
    pub async fn run(mut self: Box<Self>, port: u16) -> Option<JoinFailure> {
        let mut failed = "the peer connection failed";
        let Ended(reason) = match self.drive(&mut failed).await {
            Ok(()) => Ended(None),
            Err(ended) => ended,
        };
        if let Some(reason) = reason {
            debug!("A NetherNet connection ended: {reason:?}");
            self.shared.end(reason);
        }
        self.shared.closed.store(true, Ordering::Release);
        self.goodbye().await;
        self.done.send_replace(true);
        let stopped = self.accepted.is_closed();
        (self.channel.is_some() && !stopped).then_some(JoinFailure {
            player: self.player,
            client: self.signaled.address,
            reason: failed,
            progress: self.progress,
            port,
            relayed: self.wire.route.is_relayed(),
        })
    }

    async fn drive(&mut self, failed: &mut &'static str) -> Result<(), Ended> {
        let handshake_over = Instant::now() + self.handshake_timeout;
        // A ticket not only has to be used in time, the player also has to log in with it
        let mut ticket_over = self.ticket.as_ref().map(|ticket| ticket.expires);
        let mut closing: Option<Instant> = None;
        loop {
            let mut wake = self.drain().await?;
            if self.hand_over()? {
                continue;
            }
            if self.has_unfinished()? {
                wake = wake.min(Instant::now() + UNFINISHED_INTERVAL);
            }
            let held = self.held();
            self.shared.in_transport.store(held - self.waiting.bytes, Ordering::Release);
            self.shared.waiting.store(self.waiting.bytes, Ordering::Release);
            if let Some(deadline) = closing {
                if held == 0 || Instant::now() >= deadline {
                    return Ok(());
                }
                wake = wake.min(deadline);
            } else if self.channel.is_some() {
                let deadline = ticket_over.map_or(handshake_over, |expires| expires.min(handshake_over));
                if Instant::now() >= deadline {
                    *failed = TIMED_OUT;
                    return Ok(());
                }
                wake = wake.min(deadline);
            } else if let Some(expires) = ticket_over {
                if !self.binding.is_pending() {
                    ticket_over = None;
                } else if Instant::now() >= expires {
                    return Err(Ended(Some(DisconnectReason::TimedOut)));
                } else {
                    wake = wake.min(expires);
                }
            }

            tokio::select! {
                datagram = self.wire.next() => match datagram {
                    Some(datagram) if self.has_room()? => self.receive(datagram)?,
                    Some(_) => {}
                    None => return Ok(()),
                },
                command = self.commands.recv(), if closing.is_none() => match command {
                    Some(Command::Send(message)) => {
                        // The transport only knows the time of its last input. After a quiet moment what it sends now
                        // would be late already, count as lost, and make everything after it slow.
                        self.input(Input::Timeout(Instant::now()))?;
                        self.shared.waiting.fetch_add(message.len(), Ordering::AcqRel);
                        self.shared.handed_over.fetch_sub(message.len(), Ordering::AcqRel);
                        self.waiting.push(message);
                    }
                    // Also when the session dropped the channel without closing it
                    Some(Command::Close) | None if self.shared.reason.get().is_some() => return Ok(()),
                    Some(Command::Close) | None => closing = Some(Instant::now() + DRAIN_TIMEOUT),
                },
                // The listener stopped, so nobody is left to take the client
                () = self.accepted.closed(), if self.channel.is_some() => return Ok(()),
                () = tokio::time::sleep_until(wake.into()) => self.input(Input::Timeout(Instant::now()))?,
            }
        }
    }

    /// Sends and handles everything the transport has, and returns when it wants to be woken.
    async fn drain(&mut self) -> Result<Instant, Ended> {
        loop {
            match self.wire.rtc.poll_output() {
                Ok(Output::Timeout(wake)) => return Ok(wake),
                Ok(Output::Transmit(datagram)) => {
                    // STUN goes everywhere, DTLS only along the selected pair
                    if datagram.contents.first().is_some_and(|first| *first >= 20)
                        && self.selected.replace(datagram.destination) != Some(datagram.destination)
                    {
                        self.on_path(datagram.destination);
                    }
                    self.wire.transmit(&datagram).await;
                }
                Ok(Output::Event(event)) => self.on_event(event)?,
                Err(error) => return Err(failed(&error)),
            }
        }
    }

    fn input(&mut self, input: Input) -> Result<(), Ended> {
        if !self.observes_sctp || !matches!(input, Input::Timeout(_)) {
            return self.wire.rtc.handle_input(input).map_err(|error| failed(&error));
        }
        let (result, sctp) = sctp_proto::observe_timeout(|| self.wire.rtc.handle_input(input));
        if let Some(sctp) = sctp {
            self.shared.measured.lock().unwrap_or_else(PoisonError::into_inner).sctp = sctp;
            self.observes_sctp = false;
        }
        result.map_err(|error| failed(&error))
    }

    /// Whether what the client sends now can be taken. It is encrypted, so acknowledgements are lost as well then.
    fn has_room(&mut self) -> Result<bool, Ended> {
        if self.shared.unread.load(Ordering::Acquire) <= MAX_UNREAD_BYTES {
            self.refuses_since = None;
            return Ok(true);
        }
        if self.refuses_since.get_or_insert_with(Instant::now).elapsed() >= UNREAD_PATIENCE {
            return Err(Ended(Some(DisconnectReason::QueueTooLong)));
        }
        Ok(false)
    }

    /// Whether a message is not complete yet. Ends the connection if that takes too long, or if all clients together
    /// have too much of it and this one is to blame.
    fn has_unfinished(&mut self) -> Result<bool, Ended> {
        let mut bytes = 0;
        for channel in [&mut self.reliable, &mut self.unreliable].into_iter().flatten() {
            if channel.assembler.unfinished_bytes() > 0 {
                channel.assembler.expire(Instant::now()).map_err(broken)?;
                bytes += channel.assembler.unfinished_bytes();
            }
        }
        if self.unfinished.update(bytes) {
            debug!("Closing a NetherNet connection, as there is too much that is not complete");
            return Err(Ended(Some(DisconnectReason::SplitQueueTooLong)));
        }
        Ok(bytes > 0)
    }

    fn receive(&mut self, datagram: Datagram) -> Result<(), Ended> {
        self.wire.receive(datagram).map_err(|error| failed(&error))
    }

    fn on_event(&mut self, event: Event) -> Result<(), Ended> {
        match event {
            Event::IceConnectionStateChange(IceConnectionState::Connected | IceConnectionState::Completed)
                if self.progress == JoinProgress::None =>
            {
                self.progress = JoinProgress::IceConnected;
            }
            // Before that, checks of the client may still arrive until the handshake times out
            Event::IceConnectionStateChange(IceConnectionState::Disconnected)
                if self.progress != JoinProgress::None =>
            {
                // Java's transport gives up on unacknowledged data a little before it gives up on the path
                let waiting = self.held() > 0;
                return Err(Ended(Some(if waiting { DisconnectReason::TimedOut } else { DisconnectReason::ConnectionLost })));
            }
            Event::Connected => self.progress = JoinProgress::PeerConnected,
            Event::ChannelOpen(id, label) => self.on_open(id, &label)?,
            Event::ChannelData(data) => self.on_data(data.id, &data.data)?,
            Event::ChannelClose(id) => {
                if self.reliable.as_ref().is_some_and(|channel| channel.id == id) {
                    return Err(Ended(Some(DisconnectReason::ClosedByRemotePeer)));
                }
                self.unreliable.take_if(|channel| channel.id == id);
            }
            Event::Closed => return Err(Ended(Some(DisconnectReason::ClosedByRemotePeer))),
            Event::PeerStats(stats) => {
                let mut measured = self.shared.measured.lock().unwrap_or_else(PoisonError::into_inner);
                let pair = stats.selected_candidate_pair;
                measured.round_trip = pair.and_then(|pair| pair.current_round_trip_time).or(measured.round_trip);
                self.handed_over_at_most = handed_over_at_most(measured.round_trip);
                self.observes_sctp = true;
            }
            _ => {}
        }
        Ok(())
    }

    fn on_open(&mut self, id: ChannelId, label: &str) -> Result<(), Ended> {
        let (slot, reliable) = match label {
            RELIABLE_CHANNEL_LABEL => (&mut self.reliable, true),
            UNRELIABLE_CHANNEL_LABEL => (&mut self.unreliable, false),
            _ => {
                debug!("Closing a data channel no Bedrock client opens");
                self.wire.rtc.direct_api().close_data_channel(id);
                return Ok(());
            }
        };
        if slot.is_some() {
            debug!("Closing a second data channel of one kind");
            self.wire.rtc.direct_api().close_data_channel(id);
            return Ok(());
        }
        *slot = Some(DataChannel {
            id,
            assembler: MessageAssembler::new(reliable),
        });

        let (Some(_), Some(_), Some(remote)) = (&self.reliable, &self.unreliable, self.selected) else {
            return Ok(());
        };
        if let Some(channel) = self.channel.take() {
            let media = self.media_at(remote);
            self.media = Some(media);
            let connection = Connection::from_nethernet(NetherNetChannel {
                reported: SourcedAddress::reported(self.signaled, media, self.prefer_proxied),
                ..channel
            });
            if self.accepted.try_send(connection).is_err() {
                debug!("Closing a client nobody accepts");
                return Err(Ended(None));
            }
            if let Some(ticket) = self.ticket.take() {
                (ticket.on_open)(remote);
            }
        }
        Ok(())
    }

    /// What the other end of a path is. A TURN relay counts as one only by the client's word.
    fn media_at(&self, remote: SocketAddr) -> SourcedAddress {
        let via = self.wire.route.relay_of(remote);
        let source = if self.turn_relays.contains(&remote) {
            AddressSource::Turn
        } else if via.is_some() {
            AddressSource::IceProxyProtocol
        } else {
            AddressSource::Ice
        };
        SourcedAddress { address: remote, source, via }
    }

    /// Takes note of the path ICE selected. Once connected, the client's own address is reported as
    /// soon as a path to it takes the place of its TURN relay.
    fn on_path(&mut self, remote: SocketAddr) {
        let kind = self.candidates.get(&remote).map_or("prflx", String::as_str);
        self.shared.measured.lock().unwrap_or_else(PoisonError::into_inner).path = format!("host -> {kind}");
        let Some(taken) = self.media else {
            return; // Not connected yet
        };
        let media = self.media_at(remote);
        if taken.gives_way_to(media, self.wire.route.is_relayed()) {
            debug!("A NetherNet connection moved off its TURN relay");
            self.media = Some(media);
            let reported = SourcedAddress::reported(self.signaled, media, self.prefer_proxied);
            let _ = self.shared.moved.set(reported);
        }
    }

    fn on_data(&mut self, id: ChannelId, segment: &[u8]) -> Result<(), Ended> {
        let channels = [&mut self.reliable, &mut self.unreliable];
        let Some(channel) = channels.into_iter().flatten().find(|channel| channel.id == id) else {
            return Ok(());
        };
        let message = channel.assembler.decode(segment).map_err(broken)?;
        let Some(message) = message else {
            return Ok(());
        };
        let size = message.len() + MESSAGE_OVERHEAD;
        let unread = self.shared.unread.fetch_add(size, Ordering::AcqRel) + size;
        if unread > MAX_QUEUED_BYTES {
            return Err(Ended(Some(DisconnectReason::QueueTooLong)));
        }
        // Fails only when the session is gone, which the commands report as well
        let _ = self.messages.send(message);
        Ok(())
    }

    /// Gives the transport what it may have of the messages that wait. Returns whether that was anything.
    fn hand_over(&mut self) -> Result<bool, Ended> {
        let id = self.reliable.as_ref().map(|channel| channel.id);
        let Some(mut channel) = id.and_then(|id| self.wire.rtc.channel(id)) else {
            self.waiting = Waiting::default(); // Closing already
            return Ok(false);
        };
        let mut any = false;
        while channel.buffered_amount() < self.handed_over_at_most {
            let Some(segment) = self.waiting.next_segment() else { break };
            match channel.write(true, &segment) {
                Ok(true) => any = true,
                Ok(false) => return Err(Ended(Some(DisconnectReason::QueueTooLong))),
                Err(error) => return Err(failed(&error)),
            }
        }
        Ok(any)
    }

    /// What the client has not acknowledged, also what the transport does not have yet.
    fn held(&mut self) -> usize {
        let id = self.reliable.as_ref().map(|channel| channel.id);
        let in_transport = id
            .and_then(|id| self.wire.rtc.channel(id))
            .map_or(0, |mut channel| channel.buffered_amount());
        in_transport + self.waiting.bytes
    }

    /// Tells the client that the connection is over, so that it need not find out by itself.
    async fn goodbye(&mut self) {
        if self.wire.rtc.close().is_err() {
            return;
        }
        let deadline = Instant::now() + GOODBYE_TIMEOUT;
        while self.wire.rtc.is_alive() && Instant::now() < deadline {
            let wake = loop {
                match self.wire.rtc.poll_output() {
                    Ok(Output::Timeout(wake)) => break wake.min(deadline),
                    Ok(Output::Transmit(datagram)) => {
                        self.wire.transmit(&datagram).await;
                    }
                    Ok(Output::Event(_)) => {}
                    Err(_) => return,
                }
            };
            if !self.wire.rtc.is_alive() {
                return;
            }
            let handled = tokio::select! {
                Some(datagram) = self.wire.next() => self.receive(datagram),
                () = tokio::time::sleep_until(wake.into()) => self.input(Input::Timeout(Instant::now())),
            };
            if handled.is_err() {
                return;
            }
        }
    }
}

fn broken(framing: BrokenFraming) -> Ended {
    debug!("Closing a NetherNet connection: {}", framing.what);
    Ended(Some(framing.reason))
}

fn failed(error: &str0m::RtcError) -> Ended {
    debug!("The transport of a NetherNet connection failed: {error}");
    Ended(Some(DisconnectReason::TransportFailed))
}

/// Ported from: org/cloudburstmc/netty/channel/nethernet/JoinFailedMessageTest.java
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_waits_goes_out_in_segments_and_leaves_no_room_behind() {
        let mut waiting = Waiting::default();
        for size in [25_000, 0, 1] {
            waiting.push(vec![7; size].into());
        }
        assert_eq!(waiting.bytes, 25_001);
        let segments: Vec<_> = std::iter::from_fn(|| waiting.next_segment()).map(|it| (it[0], it.len())).collect();
        assert_eq!(segments, [(2, 10_000), (1, 10_000), (0, 5003), (0, 2)]);
        assert_eq!((waiting.bytes, waiting.messages.capacity()), (0, 0));
    }

    #[test]
    fn a_client_far_away_gets_more_at_once() {
        assert_eq!(handed_over_at_most(None), FIRST_HANDED_OVER);
        for (milliseconds, most) in [(1, LEAST_HANDED_OVER), (60, 150_000), (500, MOST_HANDED_OVER)] {
            assert_eq!(handed_over_at_most(Some(Duration::from_millis(milliseconds))), most);
        }
    }

    #[test]
    fn says_what_kept_a_client_out() {
        let failure = |progress, relayed| JoinFailure {
            player: None,
            client: ([127, 0, 0, 1], 1).into(),
            reason: "timed out",
            progress,
            port: 19132,
            relayed,
        };
        for (progress, relayed, message, detail) in [
            (
                JoinProgress::None,
                false,
                "Steve could not connect over NetherNet: no network path to this server was found. Their device needs \
                 to reach UDP port 19132 on one of the addresses this server advertises.",
                "timed out",
            ),
            (
                JoinProgress::None,
                true,
                "Steve could not connect over NetherNet: nothing arrived through the PROXY protocol relays this server \
                 advertises. Each relay has to forward to UDP port 19132 and be listed.",
                "timed out",
            ),
            (
                JoinProgress::IceConnected,
                false,
                "Steve could not connect over NetherNet: their device answered this server, but the connection stalled \
                 after that. A firewall or a hosting provider's DDoS filter may be dropping other packets their device \
                 sends to UDP port 19132.",
                "timed out, after ICE connected",
            ),
            (
                JoinProgress::IceConnected,
                true,
                "Steve could not connect over NetherNet: their device answered this server, but the connection stalled \
                 after that. A firewall or a hosting provider's DDoS filter may be dropping other packets their device \
                 sends through the PROXY protocol relays.",
                "timed out, after ICE connected",
            ),
            (
                JoinProgress::PeerConnected,
                false,
                "Steve reached this server over NetherNet, but the connection did not finish setting up.",
                "timed out, after the peer connected",
            ),
        ] {
            let failure = failure(progress, relayed);
            assert_eq!((failure.message("Steve").as_str(), failure.detail().as_str()), (message, detail));
        }
    }
}
