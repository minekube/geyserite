//! One client's WebRTC connection and the message channel a session uses it through.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/NetherNetChannel.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/NetherNetChannel.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/NetherNetChildChannel.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/NetherNetChildChannel.java

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use bytes::Bytes;
use str0m::channel::ChannelId;
use str0m::net::{Protocol, Receive};
use str0m::{Event, IceConnectionState, Input, Output, Rtc};
use tokio::sync::{mpsc, watch, Mutex};
use tracing::debug;

use super::framing::{segment_count, segments, MessageAssembler};
use super::identity::{PlayerIdentity, TransportIdentityBinding};
use super::mux::{Datagram, Route};
use super::{MAX_QUEUED_BYTES, RELIABLE_CHANNEL_LABEL, UNRELIABLE_CHANNEL_LABEL};
use crate::network::{Connection, ConnectionError};

/// How long a client has from its offer until both data channels are open.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a closing connection waits until the client has everything, such as the reason it is
/// disconnected for.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the goodbye itself may take after that.
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(1);
/// How long closing holds its caller up. The connection keeps draining on its own.
const CLOSE_WAIT: Duration = Duration::from_millis(500);

/// Why a connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisconnectReason {
    ClosedByRemotePeer,
    /// The client can no longer be reached.
    ConnectionLost,
    /// The encrypted transport broke.
    TransportFailed,
    /// The client broke the framing.
    BadPacket,
    /// More waits to be sent, or to be read, than the connection may hold.
    QueueTooLong,
    /// The client sent a message over the size limit.
    SplitQueueTooLong,
}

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
    progress: JoinProgress,
    port: u16,
}

impl JoinFailure {
    /// What an operator can do about it, for a player to be called `who`.
    pub fn message(&self, who: &str) -> String {
        match self.progress {
            JoinProgress::PeerConnected => format!(
                "{who} reached this server over NetherNet, but the connection did not finish setting up."
            ),
            JoinProgress::IceConnected => format!(
                "{who} could not connect over NetherNet: their device answered this server, but the connection \
                 stalled after that. A firewall or a hosting provider's DDoS filter may be dropping other packets \
                 their device sends to UDP port {}.",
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
    /// Bytes handed over to the task, and bytes the transport still holds.
    handed_over: AtomicUsize,
    in_transport: AtomicUsize,
    /// Bytes received that nobody has read yet.
    unread: AtomicUsize,
}

impl Shared {
    fn end(&self, reason: DisconnectReason) {
        let _ = self.reason.set(reason);
        self.closed.store(true, Ordering::Release);
    }
}

/// The message channel of a connected client.
pub(in crate::network) struct NetherNetChannel {
    remote: SocketAddr,
    commands: mpsc::UnboundedSender<Command>,
    messages: Mutex<mpsc::UnboundedReceiver<Bytes>>,
    shared: Arc<Shared>,
    /// Becomes true once the task is done.
    done: watch::Receiver<bool>,
    binding: TransportIdentityBinding,
}

impl NetherNetChannel {
    /// Where the client's traffic comes from.
    pub fn remote(&self) -> SocketAddr {
        self.remote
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
        let queued = shared.handed_over.load(Ordering::Acquire) + shared.in_transport.load(Ordering::Acquire);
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
        self.shared.unread.fetch_sub(message.len(), Ordering::AcqRel);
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

/// The task that runs one client's connection.
pub(super) struct Peer {
    rtc: Rtc,
    route: Route,
    datagrams: mpsc::Receiver<Datagram>,
    /// This side of each address family, see [`super::mux::local_side`].
    local: Vec<SocketAddr>,
    commands: mpsc::UnboundedReceiver<Command>,
    messages: mpsc::UnboundedSender<Bytes>,
    shared: Arc<Shared>,
    /// Handed out once the client is connected.
    channel: Option<NetherNetChannel>,
    accepted: mpsc::Sender<Connection>,
    reliable: Option<DataChannel>,
    unreliable: Option<DataChannel>,
    /// Where the transport last sent to, which is the pair ICE selected.
    selected: Option<SocketAddr>,
    progress: JoinProgress,
    done: watch::Sender<bool>,
}

impl Peer {
    pub fn new(
        rtc: Rtc,
        route: Route,
        datagrams: mpsc::Receiver<Datagram>,
        local: Vec<SocketAddr>,
        player: &PlayerIdentity,
        accepted: mpsc::Sender<Connection>,
    ) -> Self {
        let (command_sender, commands) = mpsc::unbounded_channel();
        let (messages, message_receiver) = mpsc::unbounded_channel();
        let (done, done_receiver) = watch::channel(false);
        let shared = Arc::<Shared>::default();
        let channel = NetherNetChannel {
            remote: local[0], // replaced by the selected pair before anyone sees it
            commands: command_sender,
            messages: Mutex::new(message_receiver),
            shared: shared.clone(),
            done: done_receiver,
            binding: TransportIdentityBinding::new(player.public_key),
        };
        Self {
            rtc,
            route,
            datagrams,
            local,
            commands,
            messages,
            shared,
            channel: Some(channel),
            accepted,
            reliable: None,
            unreliable: None,
            selected: None,
            progress: JoinProgress::None,
            done,
        }
    }

    /// Runs the connection to its end. Returns how far it got if the client never got connected.
    pub async fn run(mut self, port: u16, player: Option<String>) -> Option<JoinFailure> {
        let Ended(reason) = match self.drive().await {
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
        self.channel.is_some().then_some(JoinFailure {
            player,
            progress: self.progress,
            port,
        })
    }

    async fn drive(&mut self) -> Result<(), Ended> {
        let started = Instant::now();
        let mut closing: Option<Instant> = None;
        loop {
            let mut wake = self.drain().await?;
            let held = self.held();
            self.shared.in_transport.store(held, Ordering::Release);
            if let Some(deadline) = closing {
                if held == 0 || Instant::now() >= deadline {
                    return Ok(());
                }
                wake = wake.min(deadline);
            } else if self.channel.is_some() {
                let deadline = started + HANDSHAKE_TIMEOUT;
                if Instant::now() >= deadline {
                    debug!("A NetherNet join timed out");
                    return Ok(());
                }
                wake = wake.min(deadline);
            }

            tokio::select! {
                datagram = self.datagrams.recv() => match datagram {
                    Some(datagram) => self.receive(datagram)?,
                    None => return Ok(()),
                },
                command = self.commands.recv(), if closing.is_none() => match command {
                    Some(Command::Send(message)) => self.send(&message)?,
                    // Also when the session dropped the channel without closing it
                    Some(Command::Close) | None if self.shared.reason.get().is_some() => return Ok(()),
                    Some(Command::Close) | None => closing = Some(Instant::now() + DRAIN_TIMEOUT),
                },
                () = tokio::time::sleep_until(wake.into()) => self.input(Input::Timeout(Instant::now()))?,
            }
        }
    }

    /// Sends and handles everything the transport has, and returns when it wants to be woken.
    async fn drain(&mut self) -> Result<Instant, Ended> {
        loop {
            match self.rtc.poll_output() {
                Ok(Output::Timeout(wake)) => return Ok(wake),
                Ok(Output::Transmit(datagram)) => {
                    // STUN goes everywhere, DTLS only along the selected pair
                    if datagram.contents.first().is_some_and(|first| *first >= 20) {
                        self.selected = Some(datagram.destination);
                    }
                    self.route.send(&datagram.contents, datagram.destination).await;
                }
                Ok(Output::Event(event)) => self.on_event(event)?,
                Err(error) => return Err(failed(&error)),
            }
        }
    }

    fn input(&mut self, input: Input) -> Result<(), Ended> {
        self.rtc.handle_input(input).map_err(|error| failed(&error))
    }

    fn receive(&mut self, datagram: Datagram) -> Result<(), Ended> {
        let Datagram { source, contents } = datagram;
        let Some(&destination) = self.local.iter().find(|local| local.is_ipv4() == source.is_ipv4()) else {
            return Ok(());
        };
        let Ok(received) = Receive::new(Protocol::Udp, source, destination, &contents) else {
            return Ok(()); // Not something WebRTC sends
        };
        let input = Input::Receive(Instant::now(), received);
        if !self.rtc.accepts(&input) {
            return Ok(());
        }
        if contents[0] < 4 {
            self.route.authenticated(source);
        }
        self.input(input)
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
                return Err(Ended(Some(DisconnectReason::ConnectionLost)));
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
                self.rtc.direct_api().close_data_channel(id);
                return Ok(());
            }
        };
        if slot.is_some() {
            debug!("Closing a second data channel of one kind");
            self.rtc.direct_api().close_data_channel(id);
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
            let connection = Connection::from_nethernet(NetherNetChannel { remote, ..channel });
            if self.accepted.try_send(connection).is_err() {
                debug!("Closing a client nobody accepts");
                return Err(Ended(None));
            }
        }
        Ok(())
    }

    fn on_data(&mut self, id: ChannelId, segment: &[u8]) -> Result<(), Ended> {
        let channels = [&mut self.reliable, &mut self.unreliable];
        let Some(channel) = channels.into_iter().flatten().find(|channel| channel.id == id) else {
            return Ok(());
        };
        let message = channel.assembler.decode(segment).map_err(|broken| {
            debug!("Closing a NetherNet connection: {}", broken.what);
            Ended(Some(broken.reason))
        })?;
        let Some(message) = message else {
            return Ok(());
        };
        let unread = self.shared.unread.fetch_add(message.len(), Ordering::AcqRel) + message.len();
        if unread > MAX_QUEUED_BYTES {
            return Err(Ended(Some(DisconnectReason::QueueTooLong)));
        }
        // Fails only when the session is gone, which the commands report as well
        let _ = self.messages.send(message);
        Ok(())
    }

    fn send(&mut self, message: &[u8]) -> Result<(), Ended> {
        self.shared.handed_over.fetch_sub(message.len(), Ordering::AcqRel);
        let id = self.reliable.as_ref().map(|channel| channel.id);
        let Some(mut channel) = id.and_then(|id| self.rtc.channel(id)) else {
            return Ok(()); // Closing already
        };
        for segment in segments(message) {
            match channel.write(true, &segment) {
                Ok(true) => {}
                Ok(false) => return Err(Ended(Some(DisconnectReason::QueueTooLong))),
                Err(error) => return Err(failed(&error)),
            }
        }
        Ok(())
    }

    /// What the transport has not seen acknowledged.
    fn held(&mut self) -> usize {
        let id = self.reliable.as_ref().map(|channel| channel.id);
        id.and_then(|id| self.rtc.channel(id))
            .map_or(0, |mut channel| channel.buffered_amount())
    }

    /// Tells the client that the connection is over, so that it need not find out by itself.
    async fn goodbye(&mut self) {
        if self.rtc.close().is_err() {
            return;
        }
        let deadline = Instant::now() + GOODBYE_TIMEOUT;
        while self.rtc.is_alive() && Instant::now() < deadline {
            let wake = loop {
                match self.rtc.poll_output() {
                    Ok(Output::Timeout(wake)) => break wake.min(deadline),
                    Ok(Output::Transmit(datagram)) => {
                        self.route.send(&datagram.contents, datagram.destination).await;
                    }
                    Ok(Output::Event(_)) => {}
                    Err(_) => return,
                }
            };
            if !self.rtc.is_alive() {
                return;
            }
            let handled = tokio::select! {
                Some(datagram) = self.datagrams.recv() => self.receive(datagram),
                () = tokio::time::sleep_until(wake.into()) => self.input(Input::Timeout(Instant::now())),
            };
            if handled.is_err() {
                return;
            }
        }
    }
}

fn failed(error: &str0m::RtcError) -> Ended {
    debug!("The transport of a NetherNet connection failed: {error}");
    Ended(Some(DisconnectReason::TransportFailed))
}
