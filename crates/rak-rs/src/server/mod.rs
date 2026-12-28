//! The server side: a socket for pings, handshakes and all connections, or several that share a port.
//!
//! Ported from: org/cloudburstmc/netty/channel/raknet/RakServerChannel.java
//! Ported from: org/cloudburstmc/netty/channel/raknet/config/DefaultRakServerConfig.java
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/server/RakServerOfflineHandler.java
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/server/RakServerRouteHandler.java
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/server/RakProxyServerHandler.java
//! Link: https://github.com/CloudburstMC/Network/tree/develop/transport-raknet/src/main/java/org/cloudburstmc/netty

pub(crate) mod cookie;
mod limits;

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::{BufMut, Bytes, BytesMut};
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot};
use tokio::task::{AbortHandle, JoinHandle};
use tracing::{debug, trace};

use self::cookie::{CookieMode, Cookies};
use self::limits::RateLimiter;
pub use self::limits::{Throttle, Throttled};
use crate::connection::{self, now, Accepted, Connection, DATAGRAM_QUEUE};
use crate::protocol::{
    id, ip_header_size, offline, write_address, Malformed, ReadExt, DEFAULT_GLOBAL_PACKET_LIMIT, DEFAULT_PACKET_LIMIT,
    MAGIC, MAXIMUM_MTU, MINIMUM_MTU, PROTOCOL_VERSION, SESSION_TIMEOUT, UDP_HEADER_SIZE,
};
use crate::proxy_protocol;

/// Connections that wait for [`Listener::accept`] before more are turned away.
const ACCEPT_QUEUE: usize = 256;
/// What Netty reads of a datagram. No MTU is that large, but a system puts together up to 64 KiB from fragments, and a
/// message that waits keeps all of the datagram it came in.
const MAX_DATAGRAM: usize = 2048;
const CLEANUP_INTERVAL: i64 = 1000;
/// How many clients of proxies are known at once. Anybody who reaches the port can claim to be a proxy with many.
const MAX_PROXIED_CLIENTS: usize = 65_536;
/// The default of most systems is too small for the bursts of several players loading chunks. The system may grant less.
const SOCKET_BUFFER: usize = 4 * 1024 * 1024;

/// Answers for the server while a client has no connection yet. Called on the task that serves everyone,
/// so it must not block.
pub trait ServerHandler: Send + Sync + 'static {
    /// What a ping shows. `guid` identifies this server.
    fn ping(&self, guid: u64, client: SocketAddr) -> String;

    /// Whether `sender` is a proxy that may tell the address of a client. Only asked with PROXY protocol. Nobody else gets
    /// an answer.
    fn is_proxy(&self, sender: IpAddr) -> bool {
        let _ = sender;
        true
    }

    /// Whether `client` may connect. `sender` is the proxy in front of it, or the client itself.
    fn accepts(&self, sender: SocketAddr, client: SocketAddr) -> bool {
        let _ = (sender, client);
        true
    }
}

#[derive(Debug, Clone)]
pub struct ListenerConfig {
    /// Identifies this server to clients.
    pub guid: u64,
    /// RakNet versions it speaks, in ascending order.
    pub supported_protocols: Vec<u8>,
    pub min_mtu: u16,
    pub max_mtu: u16,
    /// Datagrams one address may send within 10 ms. 0 turns this and the global limit off.
    pub packet_limit: u32,
    pub global_packet_limit: u32,
    pub cookie_mode: CookieMode,
    pub cookie_secret: [u8; 32],
    pub throttle: Option<Throttle>,
    /// Whether a proxy tells the address of each client with a PROXY protocol header.
    pub proxy_protocol: bool,
    /// How many bytes the system keeps until they are read. What doesn't fit is lost, and clients send it again.
    pub receive_buffer: usize,
    /// How many sockets share the port, each with a task, clients and limits of its own. Linux spreads the clients by
    /// their address. One where the system has no `SO_REUSEPORT`.
    pub sockets: usize,
}

impl Default for ListenerConfig {
    fn default() -> Self {
        Self {
            guid: rand::random(),
            supported_protocols: vec![PROTOCOL_VERSION],
            min_mtu: MINIMUM_MTU,
            max_mtu: MAXIMUM_MTU,
            packet_limit: DEFAULT_PACKET_LIMIT,
            global_packet_limit: DEFAULT_GLOBAL_PACKET_LIMIT,
            cookie_mode: CookieMode::Active,
            cookie_secret: rand::random(),
            throttle: None,
            proxy_protocol: false,
            receive_buffer: SOCKET_BUFFER,
            sockets: 1,
        }
    }
}

/// Listens until it is dropped, which also disconnects everyone.
#[derive(Debug)]
pub struct Listener {
    address: SocketAddr,
    accepted: mpsc::Receiver<Connection>,
    servers: Vec<RunningServer>,
}

#[derive(Debug)]
struct RunningServer {
    shutdown: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

/// The sockets of a listener. They only share the port if the system knows how.
fn bind_sockets(mut address: SocketAddr, config: &ListenerConfig) -> io::Result<Vec<UdpSocket>> {
    let mut sockets = Vec::new();
    let count = config.sockets.max(1);
    while sockets.len() < count {
        let kind = socket2::Domain::for_address(address);
        let socket = socket2::Socket::new(kind, socket2::Type::DGRAM, Some(socket2::Protocol::UDP))?;
        socket.set_nonblocking(true)?;
        let is_shared = count > 1 && share_port(&socket);
        for result in [socket.set_recv_buffer_size(config.receive_buffer), socket.set_send_buffer_size(SOCKET_BUFFER)] {
            if let Err(error) = result {
                debug!("Could not change a buffer of the RakNet socket: {error}");
            }
        }
        #[cfg(windows)]
        geyserite_windows::network::ignore_unreachable(&socket)?;
        socket.bind(&address.into())?;
        let socket = UdpSocket::from_std(socket.into())?;
        // The others need the port that the system chose for the first one
        address = socket.local_addr()?;
        sockets.push(socket);
        if !is_shared {
            break;
        }
    }
    Ok(sockets)
}

#[cfg(unix)]
fn share_port(socket: &socket2::Socket) -> bool {
    let result = socket.set_reuse_port(true);
    if let Err(error) = &result {
        debug!("so_reuseport is not available: {error}");
    }
    result.is_ok()
}

#[cfg(not(unix))]
fn share_port(_: &socket2::Socket) -> bool {
    false
}

impl Listener {
    #[expect(clippy::unused_async, reason = "it starts tasks, so it only works inside of a runtime")]
    pub async fn bind(
        address: SocketAddr,
        mut config: ListenerConfig,
        handler: impl ServerHandler,
    ) -> io::Result<Self> {
        // Nobody may agree on datagrams that are ignored
        config.max_mtu = config.max_mtu.min(MAX_DATAGRAM as u16);
        let sockets = bind_sockets(address, &config)?;
        let address = sockets[0].local_addr()?;
        let (accept, accepted) = mpsc::channel(ACCEPT_QUEUE);
        let handler: Arc<dyn ServerHandler> = Arc::new(handler);
        let servers = sockets.into_iter().map(|socket| {
            #[expect(clippy::disallowed_methods, reason = "every connection only ends once")]
            let (ended_sender, ended) = mpsc::unbounded_channel();
            let server = Server {
                socket: Arc::new(socket),
                rate_limiter: RateLimiter::new(config.packet_limit, config.global_packet_limit),
                throttled: Throttled::new(config.throttle),
                cookies: Cookies::new(config.cookie_secret),
                config: config.clone(),
                handler: handler.clone(),
                children: HashMap::new(),
                next_child: 0,
                clients: HashMap::new(),
                next_cleanup: 0,
                accept: accept.clone(),
                ended_sender,
            };
            let (shutdown, stop) = oneshot::channel();
            RunningServer { shutdown, task: tokio::spawn(server.run(ended, stop)) }
        });
        Ok(Self { address, accepted, servers: servers.collect() })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// How many sockets share the port.
    pub fn sockets(&self) -> usize {
        self.servers.len()
    }

    /// The next client whose handshake is over, or `None` if the listener broke.
    pub async fn accept(&mut self) -> Option<Connection> {
        self.accepted.recv().await
    }

    /// Disconnects everyone and returns once the port is free again.
    pub async fn close(mut self) {
        let mut tasks = Tasks(Vec::new());
        for RunningServer { shutdown, task } in self.servers.drain(..) {
            // Fails if the task is gone already
            let _ = shutdown.send(());
            tasks.0.push(task);
        }
        for task in &mut tasks.0 {
            let _ = task.await;
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        for server in &self.servers {
            server.task.abort();
        }
    }
}

/// Tasks that end with whoever waits for them.
struct Tasks(Vec<JoinHandle<()>>);

impl Drop for Tasks {
    fn drop(&mut self) {
        for task in &self.0 {
            task.abort();
        }
    }
}

/// A client with a session, from its second request on.
struct Child {
    /// Tells it apart from an earlier one of the same address
    number: u64,
    client: SocketAddr,
    datagrams: small_queue::Sender<Bytes>,
    task: AbortHandle,
}

/// What to do about a message that needs no session.
enum Offline {
    Reply(BytesMut),
    /// A session begins, but only after the reply. The session sends a ping at once, and a client that gets that first
    /// gives up, as it can't know what it is.
    Open {
        reply: BytesMut,
        mtu: u16,
        guid: u64,
    },
    Ignore,
    /// It is no such message
    Other,
}

/// What the handler says, or `None` if it panicked. That must not end the task that serves everyone.
fn guarded<T>(ask: impl FnOnce() -> T) -> Option<T> {
    panic::catch_unwind(AssertUnwindSafe(ask)).ok()
}

struct Server {
    socket: Arc<UdpSocket>,
    config: ListenerConfig,
    handler: Arc<dyn ServerHandler>,
    rate_limiter: RateLimiter,
    throttled: Throttled,
    cookies: Cookies,
    /// By the address that sends, which is a proxy's with PROXY protocol.
    children: HashMap<SocketAddr, Child>,
    next_child: u64,
    /// The client behind each address of a proxy, and when it was last heard of.
    clients: HashMap<SocketAddr, (SocketAddr, i64)>,
    /// When to forget those that are gone. Not for each new one, as anybody can send from many ports.
    next_cleanup: i64,
    accept: mpsc::Sender<Connection>,
    ended_sender: mpsc::UnboundedSender<(SocketAddr, u64)>,
}

impl Server {
    async fn run(mut self, mut ended: mpsc::UnboundedReceiver<(SocketAddr, u64)>, mut stop: oneshot::Receiver<()>) {
        let mut buffer = vec![0; 65_535];
        loop {
            tokio::select! {
                _ = &mut stop => break,
                Some((sender, number)) = ended.recv() => {
                    // A replacement for the same address may be there already
                    if self.children.get(&sender).is_some_and(|child| child.number == number) {
                        self.remove(sender);
                    }
                }
                received = self.socket.recv_from(&mut buffer) => match received {
                    Ok((length, _)) if length > MAX_DATAGRAM => {
                        trace!("Ignored a datagram of {length} bytes");
                    }
                    Ok((length, sender)) => {
                        self.receive(Bytes::copy_from_slice(&buffer[..length]), sender).await;
                    }
                    Err(error) => {
                        // Some systems report here that an earlier datagram found nobody
                        debug!("Could not receive a RakNet datagram: {error}");
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                }
            }
        }
        // Without this the sessions say goodbye, and once the last one did the channel is closed
        drop(self);
        while ended.recv().await.is_some() {}
    }

    fn remove(&mut self, sender: SocketAddr) -> Option<Child> {
        let child = self.children.remove(&sender)?;
        self.throttled.closed(child.client.ip());
        Some(child)
    }

    async fn receive(&mut self, mut datagram: Bytes, sender: SocketAddr) {
        let client = if self.config.proxy_protocol {
            match self.proxied_client(&mut datagram, sender) {
                Some(client) => client,
                None => return,
            }
        } else {
            // An IPv6 socket shows IPv4 clients with a mapped address
            SocketAddr::new(sender.ip().to_canonical(), sender.port())
        };
        if !self.rate_limiter.accept(sender, now()) {
            return;
        }
        match self.offline_reply(&datagram, sender, client) {
            Ok(Offline::Reply(reply)) => self.reply(&reply, sender).await,
            Ok(Offline::Open { reply, mtu, guid }) => {
                self.reply(&reply, sender).await;
                self.start_session(sender, client, mtu, guid);
            }
            Ok(Offline::Ignore) => {}
            Ok(Offline::Other) => {
                if let Some(child) = self.children.get(&sender) {
                    // Dropped if it is full, like any other loss the session makes up for it
                    let _ = child.datagrams.try_send(datagram);
                }
            }
            Err(error) => trace!("Ignored a broken RakNet message: {error}"),
        }
    }

    async fn reply(&self, reply: &[u8], sender: SocketAddr) {
        if let Err(error) = self.socket.send_to(reply, sender).await {
            trace!("Could not answer a RakNet datagram: {error}");
        }
    }

    /// The client a proxy sends this for. Reads the header off the datagram that brings one.
    fn proxied_client(&mut self, datagram: &mut Bytes, sender: SocketAddr) -> Option<SocketAddr> {
        let now = now();
        let expires_after = SESSION_TIMEOUT.as_millis() as i64;
        if let Some((client, seen)) = self.clients.get_mut(&sender).filter(|(_, seen)| now - *seen < expires_after) {
            *seen = now;
            return Some(*client);
        }
        // Java remembers the client first and only then refuses it. But what is remembered has a limit here, and nobody
        // else may use it up.
        if !guarded(|| self.handler.is_proxy(sender.ip())).unwrap_or(false) {
            debug!("Dropped a datagram of somebody who is no allowed proxy");
            return None;
        }
        let client = match proxy_protocol::decode(datagram) {
            Ok(header) => {
                *datagram = datagram.slice(header.length..);
                header.source
            }
            Err(error) => {
                debug!("Dropped a datagram without a usable PROXY header: {error}");
                return None;
            }
        };
        let Some(client) = client else {
            debug!("Dropped a datagram whose PROXY header names no client");
            return None;
        };
        // Java's `InetAddress` does that, too
        let client = SocketAddr::new(client.ip().to_canonical(), client.port());
        if now >= self.next_cleanup {
            self.next_cleanup = now + CLEANUP_INTERVAL;
            self.clients.retain(|_, (_, seen)| now - *seen < expires_after);
        }
        if self.clients.len() >= MAX_PROXIED_CLIENTS && !self.clients.contains_key(&sender) {
            debug!("Dropped a datagram of a new client, as proxies have {MAX_PROXIED_CLIENTS} already");
            return None;
        }
        self.clients.insert(sender, (client, now));
        Some(client)
    }

    /// Handles what comes before a session.
    fn offline_reply(
        &mut self,
        datagram: &Bytes,
        sender: SocketAddr,
        client: SocketAddr,
    ) -> Result<Offline, Malformed> {
        let mut message = datagram.clone();
        let Ok(packet) = message.u8() else {
            return Ok(Offline::Ignore);
        };
        let ping_time = if packet == id::UNCONNECTED_PING && message.len() >= 8 { message.u64()? } else { 0 };
        if !matches!(packet, id::UNCONNECTED_PING | id::OPEN_CONNECTION_REQUEST_1 | id::OPEN_CONNECTION_REQUEST_2)
            || !message.starts_with(&MAGIC)
        {
            return Ok(Offline::Other);
        }
        let message = message.slice(MAGIC.len()..);
        match packet {
            id::UNCONNECTED_PING => Ok(self.pong(ping_time, client).map_or(Offline::Ignore, Offline::Reply)),
            id::OPEN_CONNECTION_REQUEST_1 => self.first_request(message, sender, client).map(Offline::Reply),
            _ => self.second_request(message, sender, client),
        }
    }

    fn pong(&self, ping_time: u64, client: SocketAddr) -> Option<BytesMut> {
        let status = guarded(|| self.handler.ping(self.config.guid, client))?;
        let mut pong = BytesMut::with_capacity(35 + status.len());
        pong.put_u8(id::UNCONNECTED_PONG);
        pong.put_u64(ping_time);
        pong.put_u64(self.config.guid);
        pong.put_slice(&MAGIC);
        pong.put_u16(status.len() as u16);
        pong.put_slice(status.as_bytes());
        Some(pong)
    }

    /// Agrees on the RakNet version and an MTU.
    fn first_request(&self, mut message: Bytes, sender: SocketAddr, client: SocketAddr) -> Result<BytesMut, Malformed> {
        if !guarded(|| self.handler.accepts(sender, client)).unwrap_or(false) {
            return Ok(self.refusal(id::CONNECTION_BANNED));
        }
        let protocol_version = message.u8()?;
        // The client pads this message to the size it tries
        let mtu = message.len() + 1 + MAGIC.len() + 1 + ip_header_size(sender.ip().to_canonical()) + UDP_HEADER_SIZE;
        if !self.config.supported_protocols.contains(&protocol_version) {
            debug!("Refused a client with RakNet version {protocol_version}");
            let mut reply = BytesMut::with_capacity(26);
            reply.put_u8(id::INCOMPATIBLE_PROTOCOL_VERSION);
            reply.put_u8(self.config.supported_protocols.last().copied().unwrap_or(PROTOCOL_VERSION));
            reply.put_slice(&MAGIC);
            reply.put_u64(self.config.guid);
            return Ok(reply);
        }
        let mut reply = offline(id::OPEN_CONNECTION_REPLY_1);
        reply.put_u64(self.config.guid);
        let send_cookie = self.config.cookie_mode == CookieMode::Active;
        reply.put_u8(send_cookie.into());
        if send_cookie {
            reply.put_u32(self.cookies.generate(sender, protocol_version, unix_time()));
        }
        reply.put_u16(mtu.min(self.config.max_mtu.into()).max(self.config.min_mtu.into()) as u16);
        Ok(reply)
    }

    /// Starts a session.
    fn second_request(
        &mut self,
        mut message: Bytes,
        sender: SocketAddr,
        client: SocketAddr,
    ) -> Result<Offline, Malformed> {
        let mode = self.config.cookie_mode;
        if mode != CookieMode::Invalid {
            let cookie = message.u32()?;
            if !self.cookies.is_valid(cookie, sender, mode, unix_time()) {
                trace!("Ignored a RakNet client with an invalid cookie");
                // Likely not from this address at all, so do not send anything there
                return Ok(Offline::Ignore);
            }
            message.u8()?; // Whether the client wrote a challenge
        }
        message.address()?; // Of this server
        let mtu = message.u16()?;
        let guid = message.u64()?;
        if !(self.config.min_mtu..=self.config.max_mtu).contains(&mtu) {
            debug!("Refused a RakNet client with an MTU of {mtu}");
            // A client should have settled on a valid one by now
            return Ok(Offline::Reply(self.refusal(id::ALREADY_CONNECTED)));
        }
        if self.children.contains_key(&sender) {
            if !mode.proves_address() {
                // Could be spoofed, so the open connection stays
                debug!("Refused a RakNet client that is connected already");
                return Ok(Offline::Reply(self.refusal(id::ALREADY_CONNECTED)));
            }
            // Also taken when the client asks again with another MTU, which then counts for both sides
            if let Some(replaced) = self.remove(sender) {
                replaced.task.abort();
            }
        }
        if !self.throttled.accept(client.ip(), now()) {
            debug!("Refused a RakNet client whose address connects too often");
            return Ok(Offline::Reply(self.refusal(id::ALREADY_CONNECTED)));
        }
        let mut reply = offline(id::OPEN_CONNECTION_REPLY_2);
        reply.put_u64(self.config.guid);
        write_address(&mut reply, SocketAddr::new(sender.ip().to_canonical(), sender.port()));
        reply.put_u16(mtu);
        reply.put_u8(0); // Security
        Ok(Offline::Open { reply, mtu, guid })
    }

    fn start_session(&mut self, sender: SocketAddr, client: SocketAddr, mtu: u16, guid: u64) {
        let number = self.next_child;
        self.next_child += 1;
        let (datagrams, receiver) = small_queue::bounded(DATAGRAM_QUEUE);
        let ended = self.ended_sender.clone();
        let runner = connection::server(Accepted {
            socket: self.socket.clone(),
            peer: sender,
            remote: client,
            proxied: self.config.proxy_protocol,
            mtu,
            guid,
            datagrams: receiver,
            accept: self.accept.clone(),
            on_end: Box::new(move || {
                // Fails once the listener is gone, and then nobody has to know
                let _ = ended.send((sender, number));
            }),
        });
        let task = tokio::spawn(runner.run()).abort_handle();
        self.children.insert(sender, Child { number, client, datagrams, task });
    }

    fn refusal(&self, packet: u8) -> BytesMut {
        let mut reply = offline(packet);
        reply.put_u64(self.config.guid);
        reply
    }
}

fn unix_time() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as u64)
}
