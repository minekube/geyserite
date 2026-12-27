//! A connection as its user sees it, and the task that runs its session.
//!
//! Ported from: org/cloudburstmc/netty/channel/raknet/RakChildChannel.java
//! Ported from: org/cloudburstmc/netty/channel/TransportDisconnectReason.java
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/server/RakServerOnlineInitialHandler.java
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/client/RakClientOnlineInitialHandler.java
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/common/RakUnhandledMessagesQueue.java
//! Link: https://github.com/CloudburstMC/Network/tree/develop/transport-raknet/src/main/java/org/cloudburstmc/netty

use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use bytes::{BufMut, Bytes, BytesMut};
use tokio::net::UdpSocket;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, oneshot, watch, Mutex};
use tracing::{debug, trace};

use crate::protocol::{
    id, offline, write_address, Malformed, ReadExt, Reliability, FLAG_ACK, FLAG_NACK, FLAG_VALID, SESSION_TIMEOUT,
};
use crate::session::{max_message_size, Priority, Session, MAX_QUEUED_BYTES};
use crate::statistics::{Measured, Statistics};
use crate::ticks::Ticks;

/// Datagrams that wait for the session before more are dropped, as a full socket would.
pub(crate) const DATAGRAM_QUEUE: usize = 2048;
/// Messages that wait to be read before the connection is given up.
const MESSAGE_QUEUE: usize = 8192;
/// Bytes that wait to be read before nothing more is taken. The peer has to send it again later, as if it was
/// lost. One more message always fits.
const MAX_UNREAD_BYTES: usize = 2 * 1024 * 1024;
/// How long a peer may send more than is read, in milliseconds.
const UNREAD_PATIENCE: i64 = 5000;
/// Charged per unread message on top of its bytes, or tiny ones would cost a peer nothing.
const MESSAGE_OVERHEAD: usize = 64;
/// Messages held until the handshake is over.
const MAX_EARLY_MESSAGES: usize = 128;
const MAX_EARLY_BYTES: usize = 256 * 1024;
/// Addresses of its own that a peer lists in the handshake.
const INTERNAL_ADDRESSES: usize = 10;

/// Why a connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisconnectReason {
    ClosedByRemotePeer,
    /// This side is shutting down.
    ShuttingDown,
    /// This side ended it.
    Disconnected,
    /// The remote stopped answering.
    TimedOut,
    ConnectionRequestFailed,
    /// The server says this address is connected already.
    AlreadyConnected,
    /// The server is full.
    NoFreeIncomingConnections,
    IncompatibleProtocolVersion,
    /// The server says this address connected too recently.
    IpRecentlyConnected,
    /// The remote sent something invalid.
    BadPacket,
    /// More waits to be sent, or to be read, than the connection may hold.
    QueueTooLong,
    /// The remote sent more split messages than could be reassembled.
    SplitQueueTooLong,
    /// The remote sent more messages out of order than could be held.
    OrderingQueueTooLong,
    /// The remote can no longer be reached.
    ConnectionLost,
    /// The transport itself broke, such as its encryption.
    TransportFailed,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    #[error("the connection is closed")]
    Closed,
    #[error("a message of {size} bytes is over the limit of {max}")]
    TooLarge { size: usize, max: usize },
    #[error("a message cannot be empty or start with 0xc0")]
    Invalid,
}

/// Milliseconds on a clock that never jumps.
pub(crate) fn now() -> i64 {
    START.elapsed().as_millis() as i64
}

/// When [`now`] is this time.
fn instant(time: i64) -> tokio::time::Instant {
    (*START + Duration::from_millis(time as u64)).into()
}

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

enum Command {
    Send { message: Bytes, reliability: Reliability },
    Disconnect,
}

/// Bytes that wait to be sent for the first time.
#[derive(Default)]
struct Unsent {
    /// Of messages the session did not take yet
    handed_over: AtomicUsize,
    in_session: AtomicUsize,
    /// These don't wait anymore, but still need their memory
    unacknowledged: AtomicUsize,
}

/// Dropping it disconnects.
pub struct Connection {
    remote: SocketAddr,
    proxy: Option<SocketAddr>,
    max_message_size: usize,
    commands: small_queue::Sender<Command>,
    unsent: Arc<Unsent>,
    messages: Mutex<small_queue::Receiver<Bytes>>,
    /// Bytes of them.
    unread: Arc<AtomicUsize>,
    closed: watch::Receiver<Option<DisconnectReason>>,
    measured: Arc<Measured>,
}

impl Connection {
    /// A connection that skips the handshake, on a socket of its own.
    pub fn established(socket: Arc<UdpSocket>, remote: SocketAddr, mtu: u16) -> Self {
        let (connection, runner) = client(socket, remote, mtu, Phase::Active);
        tokio::spawn(runner.run());
        connection
    }

    /// The address of the client, also if a proxy forwards it.
    pub fn remote(&self) -> SocketAddr {
        self.remote
    }

    /// The proxy that forwards this connection.
    pub fn proxy(&self) -> Option<SocketAddr> {
        self.proxy
    }

    /// Queues a message, to be sent within 10 ms unless the connection is congested.
    pub fn send(&self, message: Bytes, reliability: Reliability) -> Result<(), SendError> {
        if self.is_closed() {
            return Err(SendError::Closed);
        }
        // The session would refuse these too, but could not tell anymore
        if matches!(message.first(), None | Some(0xc0)) {
            return Err(SendError::Invalid);
        }
        if message.len() > self.max_message_size {
            return Err(SendError::TooLarge { size: message.len(), max: self.max_message_size });
        }
        self.unsent.handed_over.fetch_add(message.len(), Ordering::Relaxed);
        self.commands.send(Command::Send { message, reliability }).map_err(|_| SendError::Closed)
    }

    /// How many bytes wait to be sent for the first time.
    pub fn unsent_bytes(&self) -> usize {
        // In the order they move, so that none are missed
        self.unsent.handed_over.load(Ordering::Acquire) + self.unsent.in_session.load(Ordering::Acquire)
    }

    /// How many bytes are on their way, and are kept in case they get lost.
    pub fn unacknowledged_bytes(&self) -> usize {
        self.unsent.unacknowledged.load(Ordering::Relaxed)
    }

    /// The next message, or `None` once the connection is closed and everything was read.
    pub async fn recv(&self) -> Option<Bytes> {
        let message = self.messages.lock().await.recv().await?;
        self.unread.fetch_sub(message.len() + MESSAGE_OVERHEAD, Ordering::Relaxed);
        Some(message)
    }

    /// The bytes that arrived and were not read yet.
    pub fn unread_bytes(&self) -> usize {
        self.unread.load(Ordering::Relaxed)
    }

    /// Tells the peer, and waits until the connection is closed.
    pub async fn close(&self) {
        // Fails if it is closed already
        let _ = self.commands.send(Command::Disconnect);
        self.wait_closed().await;
    }

    /// Waits until the connection has ended, and says why.
    pub async fn wait_closed(&self) -> DisconnectReason {
        let reason = self.closed.clone().wait_for(Option::is_some).await.map_or(None, |reason| *reason);
        // Without a last word its task was dropped with the runtime
        reason.unwrap_or(DisconnectReason::ShuttingDown)
    }

    /// Why the connection ended, if it has.
    pub fn disconnect_reason(&self) -> Option<DisconnectReason> {
        *self.closed.borrow()
    }

    pub fn is_closed(&self) -> bool {
        self.disconnect_reason().is_some()
    }

    /// Whether it is closed and nothing is left to read.
    pub fn is_exhausted(&self) -> bool {
        self.is_closed() && self.messages.try_lock().is_ok_and(|messages| messages.is_empty())
    }

    /// The largest message [`Self::send`] takes.
    pub fn max_message_size(&self) -> usize {
        self.max_message_size
    }

    /// Round trip time, zero while unknown.
    pub fn ping(&self) -> Duration {
        Duration::from_millis(self.measured.ping().max(0) as u64)
    }

    /// What went over the network so far.
    pub fn statistics(&self) -> Statistics {
        self.measured.read()
    }
}

/// What a connection is still waiting for.
pub(crate) enum Phase {
    /// A server waits for the client to confirm the connection, and holds back what comes before.
    ServerHandshake {
        guid: u64,
        since: i64,
        early: Vec<Bytes>,
        /// Handed over once the client is in
        accept: Option<(Connection, mpsc::Sender<Connection>)>,
    },
    /// A client waits for the server to accept its request.
    ClientHandshake {
        guid: u64,
        done: Option<oneshot::Sender<()>>,
    },
    Active,
}

/// Runs one session until it ends.
pub(crate) struct Runner {
    // Dropped in this order: the socket is free once the end is known, and readers know why it ended
    socket: Arc<UdpSocket>,
    end: End,
    session: Session,
    phase: Phase,
    /// Where datagrams go: the client, or the proxy in front of it.
    peer: SocketAddr,
    remote: SocketAddr,
    datagrams: Datagrams,
    commands: small_queue::Receiver<Command>,
    unsent: Arc<Unsent>,
    messages: small_queue::Sender<Bytes>,
    unread: Arc<AtomicUsize>,
    /// Since when nothing is taken, because too much is unread
    refuses_since: Option<i64>,
    measured: Arc<Measured>,
}

/// Where the datagrams of the peer come from.
enum Datagrams {
    /// From the listener, that shares its socket
    Forwarded(small_queue::Receiver<Bytes>),
    /// From a socket of its own
    Own(Box<[u8; 2048]>),
}

/// Reports the end of a connection, also if its task is aborted.
struct End {
    reason: Option<DisconnectReason>,
    closed: watch::Sender<Option<DisconnectReason>>,
    on_end: Option<Box<dyn FnOnce() + Send>>,
}

impl Drop for End {
    fn drop(&mut self) {
        self.closed.send_replace(Some(self.reason.unwrap_or(DisconnectReason::Disconnected)));
        if let Some(on_end) = self.on_end.take() {
            on_end();
        }
    }
}

/// The parts of a connection that both sides share.
struct Parts {
    connection: Connection,
    commands: small_queue::Receiver<Command>,
    messages: small_queue::Sender<Bytes>,
    closed: watch::Sender<Option<DisconnectReason>>,
}

fn parts(remote: SocketAddr, proxy: Option<SocketAddr>, mtu: u16) -> Parts {
    let (command_sender, commands) = small_queue::unbounded();
    let (messages, message_receiver) = small_queue::bounded(MESSAGE_QUEUE);
    let (closed, closed_receiver) = watch::channel(None);
    let connection = Connection {
        remote,
        proxy,
        max_message_size: max_message_size(mtu, remote.ip()),
        commands: command_sender,
        unsent: Arc::default(),
        messages: Mutex::new(message_receiver),
        unread: Arc::default(),
        closed: closed_receiver,
        measured: Arc::default(),
    };
    Parts { connection, commands, messages, closed }
}

/// What a listener knows about a client whose session starts.
pub(crate) struct Accepted {
    pub socket: Arc<UdpSocket>,
    pub peer: SocketAddr,
    pub remote: SocketAddr,
    pub proxied: bool,
    pub mtu: u16,
    pub guid: u64,
    pub datagrams: small_queue::Receiver<Bytes>,
    pub accept: mpsc::Sender<Connection>,
    pub on_end: Box<dyn FnOnce() + Send>,
}

pub(crate) fn server(accepted: Accepted) -> Runner {
    let Accepted { socket, peer, remote, proxied, mtu, guid, datagrams, accept, on_end } = accepted;
    let Parts { connection, commands, messages, closed } = parts(remote, proxied.then_some(peer), mtu);
    let now = now();
    Runner {
        session: Session::new(mtu, remote.ip(), now),
        socket,
        peer,
        remote,
        datagrams: Datagrams::Forwarded(datagrams),
        commands,
        unsent: connection.unsent.clone(),
        messages,
        unread: connection.unread.clone(),
        refuses_since: None,
        measured: connection.measured.clone(),
        end: End { reason: None, closed, on_end: Some(on_end) },
        phase: Phase::ServerHandshake { guid, since: now, early: Vec::new(), accept: Some((connection, accept)) },
    }
}

pub(crate) fn client(socket: Arc<UdpSocket>, remote: SocketAddr, mtu: u16, phase: Phase) -> (Connection, Runner) {
    let Parts { connection, commands, messages, closed } = parts(remote, None, mtu);
    let runner = Runner {
        session: Session::new(mtu, remote.ip(), now()),
        phase,
        socket,
        peer: remote,
        remote,
        datagrams: Datagrams::Own(Box::new([0; 2048])),
        commands,
        unsent: connection.unsent.clone(),
        messages,
        unread: connection.unread.clone(),
        refuses_since: None,
        measured: connection.measured.clone(),
        end: End { reason: None, closed, on_end: None },
    };
    (connection, runner)
}

impl Runner {
    /// Not an `async fn`, as that has room for what it is called with and for the variable that goes to. There would
    /// be two sessions for as long as the connection stays.
    #[expect(clippy::manual_async_fn, reason = "it would be larger")]
    pub fn run(mut self) -> impl Future<Output = ()> + Send {
        async move { self.run_until_closed().await }
    }

    async fn run_until_closed(&mut self) {
        if let Phase::ClientHandshake { guid, .. } = self.phase {
            let now = now();
            let mut request = BytesMut::with_capacity(18);
            request.put_u8(id::CONNECTION_REQUEST);
            request.put_u64(guid);
            request.put_i64(now);
            request.put_u8(0); // Security
            self.session.send_own(now, request, Reliability::ReliableOrdered);
            self.transmit().await;
        }

        let mut ticks = Ticks::new(now());
        let mut tick = pin!(tokio::time::sleep_until(instant(ticks.next())));
        while self.session.closed().is_none() {
            tokio::select! {
                datagram = self.datagrams.next(&self.socket, self.peer) => match datagram {
                    Some(datagram) if self.arrived(&datagram) => {
                        ticks.wake(now());
                        if let Err(error) = self.session.receive(now(), datagram) {
                            debug!("Closing a RakNet connection that sent something broken: {error}");
                        }
                        self.handle_messages();
                    }
                    Some(_) => {}
                    None => self.session.disconnect(now(), DisconnectReason::ShuttingDown),
                },
                () = &mut tick => {
                    let now = now();
                    self.check_handshake(now);
                    self.session.tick(now);
                    // First, or what the tick sent would be counted nowhere for a moment, as if the peer had it
                    self.unsent.unacknowledged.store(self.session.unacknowledged_bytes(), Ordering::Relaxed);
                    self.unsent.in_session.store(self.session.queued_bytes(), Ordering::Release);
                    self.measured.set_ping(self.session.ping());
                    ticks.ticked(now, self.due());
                }
                command = self.commands.recv() => match command {
                    Some(Command::Send { message, reliability }) => {
                        ticks.wake(now());
                        let size = message.len();
                        if let Err(error) = self.session.send(now(), message, reliability, Priority::Normal) {
                            debug!("Could not send a RakNet message: {error}");
                        }
                        self.unsent.in_session.store(self.session.queued_bytes(), Ordering::Release);
                        self.unsent.handed_over.fetch_sub(size, Ordering::Release);
                    }
                    Some(Command::Disconnect) | None => {
                        // What was queued before goes out first, as it may say why
                        self.session.tick(now());
                        self.session.disconnect(now(), DisconnectReason::Disconnected);
                    }
                },
            }
            self.transmit().await;
            self.unsent.unacknowledged.store(self.session.unacknowledged_bytes(), Ordering::Relaxed);
            let next = instant(ticks.next());
            if tick.deadline() != next {
                tick.as_mut().reset(next);
            }
        }
        self.end.reason = self.session.closed();
        trace!("RakNet session closed: {:?}", self.end.reason);
    }

    async fn transmit(&mut self) {
        while let Some(datagram) = self.session.poll_transmit() {
            self.measured.sent(datagram.len());
            // Like any other loss, the session makes up for it
            if let Err(error) = self.socket.send_to(&datagram, self.peer).await {
                trace!("Could not send a RakNet datagram: {error}");
            }
        }
        self.measured.set_losses(self.session.resent(), self.session.missing());
    }

    /// Counts a datagram of the peer. Returns whether it can be taken.
    fn arrived(&mut self, datagram: &Bytes) -> bool {
        self.measured.received(datagram.len());
        self.has_room(now()) || is_acknowledgement(datagram)
    }

    /// Whether what the peer sends now can be taken. Ends the session if that isn't so for too long.
    fn has_room(&mut self, now: i64) -> bool {
        if self.unread.load(Ordering::Relaxed) <= MAX_UNREAD_BYTES {
            self.refuses_since = None;
            return true;
        }
        if now - *self.refuses_since.get_or_insert(now) >= UNREAD_PATIENCE {
            self.session.disconnect(now, DisconnectReason::QueueTooLong);
        }
        false
    }

    fn check_handshake(&mut self, now: i64) {
        if self.handshake_ends().is_some_and(|end| now >= end) {
            self.session.disconnect(now, DisconnectReason::TimedOut);
        }
    }

    /// When a client has to be in.
    fn handshake_ends(&self) -> Option<i64> {
        match self.phase {
            Phase::ServerHandshake { since, .. } => Some(since + SESSION_TIMEOUT.as_millis() as i64),
            _ => None,
        }
    }

    /// When to tick next, right after a tick, if nothing happens until then.
    fn due(&self) -> i64 {
        self.session.due().min(self.handshake_ends().unwrap_or(i64::MAX))
    }

    fn handle_messages(&mut self) {
        while let Some(message) = self.session.poll_message() {
            if self.session.closed().is_some() && !matches!(self.phase, Phase::Active) {
                return;
            }
            let result = match &mut self.phase {
                Phase::Active => self.deliver(message),
                Phase::ServerHandshake { .. } => self.server_handshake(message),
                Phase::ClientHandshake { .. } => self.client_handshake(message),
            };
            if let Err(error) = result {
                debug!("Closing a RakNet connection that broke its handshake: {error}");
                self.session.disconnect(now(), DisconnectReason::BadPacket);
            }
        }
    }

    fn deliver(&mut self, message: Bytes) -> Result<(), Malformed> {
        let message = without_datagram(message);
        let size = message.len() + MESSAGE_OVERHEAD;
        let unread = self.unread.fetch_add(size, Ordering::Relaxed) + size;
        // Sending fails without a reader too, but then the connection was dropped, which ends it as well
        if unread > MAX_QUEUED_BYTES || matches!(self.messages.try_send(message), Err(TrySendError::Full(_))) {
            self.session.disconnect(now(), DisconnectReason::QueueTooLong);
        }
        Ok(())
    }

    fn server_handshake(&mut self, mut message: Bytes) -> Result<(), Malformed> {
        let Phase::ServerHandshake { guid, early, accept, .. } = &mut self.phase else {
            return self.deliver(message);
        };
        match message[0] {
            id::CONNECTION_REQUEST => {
                message.u8()?;
                let requested = message.u64()?;
                let time = message.u64()?;
                let security = message.u8()? != 0;
                let now = now();
                if requested != *guid || security {
                    let mut refusal = offline(id::CONNECTION_REQUEST_FAILED);
                    refusal.put_u64(*guid);
                    self.session.refuse(refusal.freeze(), DisconnectReason::ConnectionRequestFailed);
                    return Ok(());
                }
                let mut reply = BytesMut::with_capacity(400);
                reply.put_u8(id::CONNECTION_REQUEST_ACCEPTED);
                write_address(&mut reply, self.remote);
                reply.put_u16(0); // System index
                for address in local_addresses(self.remote.ip()) {
                    write_address(&mut reply, address);
                }
                reply.put_u64(time);
                reply.put_i64(now);
                self.session.send_own(now, reply, Reliability::Unreliable);
            }
            id::NEW_INCOMING_CONNECTION => {
                let early = std::mem::take(early);
                let accept = accept.take();
                self.phase = Phase::Active;
                for message in early {
                    self.deliver(message)?;
                }
                if let Some((connection, accept)) = accept {
                    // Refused if nobody accepts connections anymore, or not fast enough. Dropping it ends it.
                    if accept.try_send(connection).is_err() {
                        self.session.disconnect(now(), DisconnectReason::NoFreeIncomingConnections);
                    }
                }
            }
            _ => {
                let bytes: usize = early.iter().map(Bytes::len).sum();
                if early.len() >= MAX_EARLY_MESSAGES || bytes + message.len() > MAX_EARLY_BYTES {
                    self.session.disconnect(now(), DisconnectReason::QueueTooLong);
                } else {
                    early.push(without_datagram(message));
                }
            }
        }
        Ok(())
    }

    fn client_handshake(&mut self, mut message: Bytes) -> Result<(), Malformed> {
        let Phase::ClientHandshake { done, .. } = &mut self.phase else {
            return self.deliver(message);
        };
        match message[0] {
            id::CONNECTION_REQUEST_ACCEPTED => {
                message.u8()?;
                message.address()?; // Of this client
                message.u16()?; // System index
                while message.len() >= 7 + 16 {
                    message.address()?;
                }
                let time = message.u64()?;
                let now = now();
                let mut reply = BytesMut::with_capacity(128);
                reply.put_u8(id::NEW_INCOMING_CONNECTION);
                write_address(&mut reply, self.remote);
                for _ in 0..INTERNAL_ADDRESSES {
                    write_address(&mut reply, SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)));
                }
                reply.put_u64(time);
                reply.put_i64(now);
                self.session.send_own(now, reply, Reliability::ReliableOrdered);
                if let Some(done) = done.take() {
                    // Without a receiver the connection was dropped, which ends it as well
                    let _ = done.send(());
                }
                self.phase = Phase::Active;
                Ok(())
            }
            _ => self.deliver(message),
        }
    }
}

impl Datagrams {
    async fn next(&mut self, socket: &UdpSocket, peer: SocketAddr) -> Option<Bytes> {
        match self {
            Self::Forwarded(datagrams) => datagrams.recv().await,
            Self::Own(buffer) => loop {
                match socket.recv_from(&mut buffer[..]).await {
                    Ok((length, from)) if from == peer && length > 0 => {
                        return Some(Bytes::copy_from_slice(&buffer[..length]));
                    }
                    Ok(_) => {}
                    // Some systems report here that the peer could not be reached. The timeout decides.
                    Err(error) => {
                        trace!("Could not receive a RakNet datagram: {error}");
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                }
            },
        }
    }
}

/// Whether it only tells what arrived, which has to be known even if nothing more is taken.
fn is_acknowledgement(datagram: &[u8]) -> bool {
    datagram.first().is_some_and(|flags| flags & FLAG_VALID != 0 && flags & (FLAG_ACK | FLAG_NACK) != 0)
}

fn local_addresses(remote: IpAddr) -> [SocketAddr; INTERNAL_ADDRESSES] {
    let (loopback, unspecified): (IpAddr, IpAddr) = match remote {
        IpAddr::V4(_) => (Ipv4Addr::LOCALHOST.into(), Ipv4Addr::UNSPECIFIED.into()),
        IpAddr::V6(_) => (Ipv6Addr::LOCALHOST.into(), Ipv6Addr::UNSPECIFIED.into()),
    };
    let mut addresses = [SocketAddr::from((unspecified, 0)); INTERNAL_ADDRESSES];
    addresses[0] = SocketAddr::from((loopback, 0));
    addresses
}

/// A message that waits keeps all of the datagram it came in, but only counts its own bytes. So small ones are copied.
fn without_datagram(message: Bytes) -> Bytes {
    const SMALL: usize = 1024;
    if message.len() < SMALL {
        Bytes::copy_from_slice(&message)
    } else {
        message
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_task_of_a_connection_has_its_session_once() {
        let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
        let (_connection, runner) = client(socket, "127.0.0.1:9".parse().unwrap(), 1400, Phase::Active);
        let task = size_of_val(&runner.run());
        let runner = size_of::<Runner>();
        assert!(task < 2 * runner, "{task} bytes for a runner of {runner}");
    }

    #[tokio::test]
    async fn a_small_message_that_waits_does_not_keep_its_datagram() {
        let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
        let (connection, mut runner) = client(socket, "127.0.0.1:9".parse().unwrap(), 1400, Phase::Active);
        for size in [1, 1000] {
            let datagram = Bytes::from(vec![0xfe; 2048]);
            runner.deliver(datagram.slice(20..20 + size)).unwrap();
            assert!(datagram.is_unique(), "a message of {size} bytes");
            assert_eq!(connection.recv().await.unwrap(), vec![0xfe; size]);
        }
    }

    #[tokio::test]
    async fn only_so_many_bytes_wait_to_be_read() {
        let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
        let (connection, mut runner) = client(socket, "127.0.0.1:9".parse().unwrap(), 1400, Phase::Active);
        let message = Bytes::from(vec![0xfe; MAX_QUEUED_BYTES / 4 - MESSAGE_OVERHEAD]);
        for _ in 0..4 {
            runner.deliver(message.clone()).unwrap();
        }
        assert_eq!(runner.session.closed(), None);
        connection.recv().await.unwrap();
        runner.deliver(message.clone()).unwrap();
        assert_eq!(runner.session.closed(), None);
        runner.deliver(message).unwrap();
        assert_eq!(runner.session.closed(), Some(DisconnectReason::QueueTooLong));
    }
}
