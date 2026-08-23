//! This is the server implementation of RakNet, allowing you to create a RakNet server.
//!
//! This module provides a [`Listener`] struct, which is responsible for listening to connections,
//! and dispatching them to a handler, as well as some other utilities.
//!
//! [`Listener`]: struct.Listener.html
#[allow(unused)]
/// Server events module. Handles things like updating the MOTD
/// for certain connections. This is a notifier channel.
pub mod event;

use std::collections::HashMap;
use std::net::ToSocketAddrs;
use std::{net::SocketAddr, sync::Arc};

#[cfg(feature = "async_std")]
use async_std::{
    channel::{bounded, Receiver, Sender},
    net::UdpSocket,
    sync::{Mutex, RwLock},
    task::{self},
};
#[cfg(feature = "async_std")]
use futures::{select, FutureExt};

use binary_util::interfaces::{Reader, Writer};
use binary_util::ByteReader;

#[cfg(feature = "async_tokio")]
use tokio::{
    net::UdpSocket,
    select,
    sync::mpsc::channel as bounded,
    sync::mpsc::{Receiver, Sender},
    sync::Mutex,
    sync::RwLock,
    task::{self},
};

use crate::connection::queue::SendQueue;
use crate::connection::{ConnMeta, Connection};
use crate::error::server::ServerError;
use crate::notify::Notify;
use crate::protocol::mcpe::motd::Motd;
use crate::protocol::packet::offline::{
    IncompatibleProtocolVersion, OfflinePacket, OpenConnectReply, SessionInfoReply, UnconnectedPong,
};
use crate::protocol::packet::RakPacket;
use crate::protocol::Magic;
use crate::rakrs_debug;
use crate::util::to_address_token;

pub(crate) type Session = (ConnMeta, Sender<Vec<u8>>, Arc<RwLock<SendQueue>>);

/// The largest MTU size this listener will accept from a client's
/// `OpenConnectRequest`. Requests above this are clamped down to it.
const MAX_ACCEPTED_MTU_SIZE: u16 = 2048;

/// This is a helper enum that allows you to pass in a `SocketAddr` or a `&str` to the `Listener::bind` function.
/// This is useful for when you want to bind to a specific address, but you don't want to parse it yourself.
///
/// This Trait will successfully parse the following:
/// - `SocketAddr::new("127.0.0.1:19132")`
/// - `"127.0.0.1:19132"`
/// - `String::from("127.0.0.1:19132")`
pub enum PossiblySocketAddr<'a> {
    SocketAddr(SocketAddr),
    Str(&'a str),
    String(String),
    ActuallyNot,
}

impl PossiblySocketAddr<'_> {
    pub fn to_socket_addr(self) -> Option<SocketAddr> {
        match self {
            PossiblySocketAddr::SocketAddr(addr) => Some(addr),
            PossiblySocketAddr::Str(addr) => {
                // we need to parse it
                Some(addr.parse::<SocketAddr>().unwrap())
            }
            PossiblySocketAddr::String(addr) => {
                if let Ok(addr) = addr.parse::<SocketAddr>() {
                    Some(addr.clone())
                } else {
                    // try to parse it as a socket addr then a string
                    if let Ok(mut addr) = addr.to_socket_addrs() {
                        if let Some(v) = addr.next() {
                            Some(v)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
            }
            _ => None,
        }
    }
}

impl From<&str> for PossiblySocketAddr<'_> {
    fn from(s: &str) -> Self {
        PossiblySocketAddr::String(s.to_string())
    }
}

impl From<String> for PossiblySocketAddr<'_> {
    fn from(s: String) -> Self {
        PossiblySocketAddr::String(s)
    }
}

impl From<SocketAddr> for PossiblySocketAddr<'_> {
    fn from(s: SocketAddr) -> Self {
        PossiblySocketAddr::SocketAddr(s)
    }
}

impl std::fmt::Display for PossiblySocketAddr<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PossiblySocketAddr::SocketAddr(addr) => write!(f, "{}", addr),
            PossiblySocketAddr::Str(addr) => write!(f, "{}", addr),
            PossiblySocketAddr::String(addr) => write!(f, "{}", addr),
            PossiblySocketAddr::ActuallyNot => write!(f, "Not a valid address!"),
        }
    }
}

/// The main server struct, this is responsible for listening to connections, and dispatching them to a handler.
/// > If you are having problems with debugging, you can use the rak-rs debug feature, which will print out
/// > all packets that are sent and recieved.
///
/// <style>
/// .warning-2 {
///     background: rgba(255,240,76,0.34) !important;
///     padding: 0.75em;
///     border-left: 2px solid #fce811;
///     font-family: "Source Serif 4", NanumBarunGothic, serif;
///  }
///
/// .warning-2 code {
///     background: rgba(211,201,88,0.64) !important;
/// }
///
/// .notice-2 {
///     background: rgba(88, 211, 255, 0.34) !important;
///     padding: 0.75em;
///     border-left: 2px solid #4c96ff;
///     font-family: "Source Serif 4", NanumBarunGothic, serif;
/// }
///
/// .notice-2 code {
///     background: rgba(88, 211, 255, 0.64) !important;
/// }
/// </style>
///
/// <div class="notice-2">
///     <strong>Notice:</strong>
///     <p>
///         Currently, the <code>Listener</code> does not support encryption, plugins, or any feature to allow you to
///         hijack the RakNet connection sequence. Currently rak_rs is a pure, bare-bones RakNet implementation. <br /><br />
///         There is currently an <a href="https://github.com/NetrexMC/RakNet/issues/48">open issue</a>
///         to add support for plugins but this is not a priority, instead you should use the <code>Connection</code> struct
///         to handle your own packets with the <code>recv</code> method.
///     </p>
/// </div>
///
/// ## A generic example
/// ```rust ignore
/// use rak_rs::server::Listener;
///
/// #[async_std::main]
/// async fn main() {
///     // Bind the server to the specified address, but do not start it.
///     let mut server = Listener::bind("0.0.0.0:19132").await.unwrap();
///
///     // Begins listening to connections
///     server.start().await.unwrap();
///
///     // Start recieving connections
///     loop {
///         let conn = server.accept().await;
///         async_std::task::spawn(handle(conn.unwrap()));
///     }
/// }
///
/// // This is a function that handles the connection, this is where you would handle the connection.
/// async fn handle(mut conn: Connection) {
///     loop {
///         // this is used to cleanup the connection
///         if conn.get_state().await.is_closed() {
///             println!("Connection closed!");
///             break;
///         }
///
///         if let Ok(pk) = conn.recv().await {
///             println!("Got a connection packet {:?} ", pk);
///         }
///     }
/// }
/// ```
///
/// ## Accepting other protocols
/// This struct allows support for other raknet protocols, however this is not recommended, because occasionally
/// the protocol may change and the Listener may not be updated to support it. This was mainly added for MCPE.
///
/// ```rust ignore
/// use rak_rs::server::Listener;
///
/// #[async_std::main]
/// async fn main() {
///     let mut server = Listener::bind("0.0.0.0:19132").await.unwrap();
///     server.versions = &[10, 11];
///     server.start().await.unwrap();
///
///     loop {
///         // .. same loop as above
///     }
/// }
/// ```
pub struct Listener {
    /// If mcpe is true, this is the default MOTD, this is
    /// the default MOTD to send to the client. You can change this later by setting
    /// a motd in the `Conn` struct.
    pub motd: Motd,
    /// A server Id, passed in unconnected pong.
    pub id: u64,
    // RakNet "cookie" handshake (an optional anti-spoofing/anti-amplification
    // extension some newer RakNet libraries added on top of `OPEN_CONNECTION_REQUEST_2`)
    // is intentionally not implemented here, and does not need to be:
    //
    // Investigated for GeyserMC/Geyser@00feb5ead, f7503addb, f5b31ddcf, 6c38dc734
    // (disabling raknet cookies / sending protocol version 11 when cookies are off /
    // fixing a race when the protocol version is set from a cookie). All four commits
    // are Geyser configuring (or, for 6c38dc734, bumping a version pin to pick up a fix
    // in) `org.cloudburstmc.netty`'s cookie-mode Netty transport - see
    // GeyserServer.java's `RAK_SERVER_COOKIE_MODE`/`RAK_PROTOCOL_VERSION` channel options
    // and CloudburstMC/Network@68fdae0 (the race: the protocol version read from a cookie
    // was applied to a child `Channel` *after* `fireChannelRead`, which registers that
    // channel on its own event-loop thread - a classic Netty channel-init race; the fix
    // sets the option before the channel is handed to the pipeline).
    //
    // None of that has an analog here: this listener never speaks the cookie extension of
    // `OPEN_CONNECTION_REQUEST_2` at all (see `OfflinePacket` in `protocol/packet/offline.rs`
    // - no cookie packet variant exists), defaults `versions` to `&[10, 11]` (the pre-cookie
    // RakNet handshake), and processes each offline packet synchronously in this listener's
    // single accept loop rather than Netty's per-child-channel event-loop model - so there is
    // no async channel-init step for a protocol-version option to race against. In other
    // words, this implementation already behaves unconditionally the way Geyser's Java side
    // behaves with `Geyser.RakSendCookie=false`. There is nothing to port.
    /// Supported versions
    pub versions: &'static [u8],
    /// Whether or not the server is being served.
    serving: bool,
    /// The current socket.
    sock: Option<Arc<UdpSocket>>,
    /// A Hashmap off all current connections along with a sending channel
    /// and some meta data like the time of connection, and the requested MTU_Size
    connections: Arc<Mutex<HashMap<SocketAddr, Session>>>,
    /// The recieve communication channel, This is used to dispatch connections between a handle
    /// It allows you to use the syntax sugar for `Listener::accept()`.
    recv_comm: Receiver<Connection>,
    send_comm: Sender<Connection>,
    // Deferred: an event-dispatch channel for `ServerEvent`/`ServerEventResponse`
    // (see `server::event`) - lets a caller intercept handshake-time behavior like
    // `SetMtuSize` and `RefreshMotdRequest`. The event types are fully defined but
    // never wired to an actual sender/receiver here; doing so means changing the
    // handshake accept path (see the commented-out call sites in this file and in
    // `connection/mod.rs`), which isn't worth the correctness risk to the connection
    // hot path without a concrete consumer driving the requirements.
    /// A Notifier (sephamore) that will wait until all notified listeners
    /// are completed, and finish closing.
    closed: Arc<Notify>,
    // This is a notifier that acknowledges all connections have been removed from the server successfully.
    // This is important to prevent memory leaks if the process is continously running.
    // cleanup: Arc<Condvar>,
}

impl Listener {
    /// Binds a new listener to the specified address provided, this will error if the address is invalid or already in use.
    /// This will not start the listener, you must call [`Listener::start`] to start listening to connections.
    ///
    /// ## Example
    /// ```ignore
    /// use rak_rs::server::Listener;
    ///
    /// async fn start() {
    ///     let mut server = Listener::bind("").await.unwrap();
    /// }
    /// ```
    ///
    /// [`PossiblySocketAddr`]: enum.PossiblySocketAddr.html
    /// [`Listener::start`]: struct.Listener.html#method.start
    pub async fn bind<I: for<'a> Into<PossiblySocketAddr<'a>>>(
        address: I,
    ) -> Result<Self, ServerError> {
        let a: PossiblySocketAddr = address.into();
        let address_r: Option<SocketAddr> = a.to_socket_addr();
        if address_r.is_none() {
            rakrs_debug!("Invalid binding value");
            return Err(ServerError::AddrBindErr);
        }

        let address = address_r.unwrap();

        let sock = match UdpSocket::bind(address).await {
            Ok(s) => s,
            Err(_) => return Err(ServerError::AddrBindErr),
        };

        // Increase UDP socket buffer sizes for high-throughput scenarios
        #[cfg(feature = "async_tokio")]
        {
            use std::os::fd::AsRawFd;
            let fd = sock.as_raw_fd();
            let buf_size: libc::c_int = 4 * 1024 * 1024; // 4MB
            unsafe {
                libc::setsockopt(
                    fd,
                    libc::SOL_SOCKET,
                    libc::SO_RCVBUF,
                    &buf_size as *const _ as *const libc::c_void,
                    std::mem::size_of::<libc::c_int>() as libc::socklen_t,
                );
                libc::setsockopt(
                    fd,
                    libc::SOL_SOCKET,
                    libc::SO_SNDBUF,
                    &buf_size as *const _ as *const libc::c_void,
                    std::mem::size_of::<libc::c_int>() as libc::socklen_t,
                );
            }
        }

        rakrs_debug!(true, "listener: Bound to {}", address);

        let server_id: u64 = rand::random();
        let motd = Motd::new(server_id, format!("{}", address.port()));

        // This channel is a Communication channel for when `Connection` structs are initialized.
        let (send_comm, recv_comm) = bounded::<Connection>(10);
        // Event-dispatch channel construction is deferred alongside the `send_evnt`/
        // `recv_evnt` fields above - see the doc comment on the `Listener` struct.
        // let (send_evnt, recv_evnt) =
        //     mpsc::channel::<(ServerEvent, oneshot::Sender<ServerEventResponse>)>(10);

        let listener = Self {
            sock: Some(Arc::new(sock)),
            id: server_id,
            versions: &[10, 11],
            motd,
            send_comm,
            recv_comm,
            // send_evnt,
            // recv_evnt: Arc::new(Mutex::new(recv_evnt)),
            serving: false,
            connections: Arc::new(Mutex::new(HashMap::new())),
            // closer: Arc::new(Semaphore::new(0)),
            closed: Arc::new(Notify::new()),
            // cleanup: Arc::new(Notify::new()),
            // cleanup: Arc::new(Condvar::new()),
        };

        return Ok(listener);
    }

    /// This method is required to be called before the server can begin listening to connections.
    /// However, you must call [`Listener::bind`] before you can call this method, as that method
    /// is responsible for creating the socket and initializing the server.
    ///
    /// ## Example
    /// ```ignore
    /// use rak_rs::server::Listener;
    /// async fn start() {
    ///     let mut server = Listener::bind("0.0.0.0:19132").await.unwrap();
    ///
    ///     // let's begin to listen to connections
    ///     server.start().await;
    /// }
    /// ```
    ///
    /// [`Listener::bind`]: struct.Listener.html#method.bind
    pub async fn start(&mut self) -> Result<(), ServerError> {
        if self.serving {
            return Err(ServerError::AlreadyOnline);
        }

        let socket = self.sock.as_ref().unwrap().clone();
        let send_comm = self.send_comm.clone();
        // let send_evt = self.send_evnt.clone();
        let server_id = self.id.clone();
        #[cfg(feature = "mcpe")]
        let default_motd = self.motd.clone();
        let connections = self.connections.clone();
        let closer = self.closed.clone();
        let connections2 = self.connections.clone();
        let closer2 = self.closed.clone();
        let versions = self.versions;

        self.serving = true;

        #[cfg(feature = "async_std")]
        let (cs, client_close_recv) = bounded::<SocketAddr>(10);
        #[cfg(feature = "async_tokio")]
        let (cs, mut client_close_recv) = bounded::<SocketAddr>(10);
        let client_close_send = Arc::new(cs);

        task::spawn(async move {
            // We allocate here to prevent constant allocation of this array
            let mut buf: [u8; 2048] = [0; 2048];
            #[cfg(feature = "mcpe")]
            let motd_default = default_motd.clone();
            loop {
                let length: usize;
                let origin: SocketAddr;

                macro_rules! recv_body {
                    ($recv: ident) => {
                        match $recv {
                            Ok((l, o)) => {
                                length = l;
                                origin = o;
                            }
                            Err(e) => {
                                match e.kind() {
                                    std::io::ErrorKind::ConnectionReset => {
                                        continue;
                                    },
                                    _ => {
                                        rakrs_debug!(true, "[SERVER-SOCKET] Failed to recieve packet! {}", e);
                                        continue;
                                    }
                                }
                            }
                        }

                        // Do a quick check to see if this a valid raknet packet, otherwise we're going to handle it normally
                        if let Ok(pk) = OfflinePacket::read(&mut ByteReader::from(&buf[..length])) {
                            // Offline packets are not buffered to the user.
                            // The reason for this is because we don't wish for the user to be able to disrupt
                            // raknet protocol, and handshaking.
                            match pk {
                                OfflinePacket::UnconnectedPing(_) => {
                                    // let (resp_tx, resp_rx) =
                                    //     oneshot::channel::<ServerEventResponse>();
                                    #[cfg(feature = "mcpe")]
                                    let motd: Motd = motd_default.clone();

                                    // if let Err(e) = send_evt.try_send((
                                    //         ServerEvent::RefreshMotdRequest(origin, motd.clone()),
                                    //         // resp_tx,
                                    //     ))
                                    // {
                                    //     match e {
                                    //         TrySendError::Full(_) => {
                                    //             rakrs_debug!(true, "[{}] Event dispatcher is full! Dropping request.", to_address_token(origin));
                                    //         }
                                    //         TrySendError::Closed(_) => {
                                    //             rakrs_debug!(true, "[{}] Event dispatcher is closed! Dropping request.", to_address_token(origin));
                                    //         }
                                    //     }
                                    // }

                                    // if let Ok(res) = resp_rx.await {
                                    //     // get the motd from the server event otherwise use defaults.
                                    //     // if let Ok(res) = res {
                                    //         match res {
                                    //             ServerEventResponse::RefreshMotd(m) => {
                                    //                 motd = m;
                                    //             }
                                    //             _ => {
                                    //                 rakrs_debug!(true, "[{}] Response to ServerEvent::RefreshMotdRequest is invalid!", to_address_token(origin));
                                    //             }
                                    //         }
                                    //     // };
                                    // }

                                    // unconnected pong signature is different if MCPE is specified.
                                    let resp = UnconnectedPong {
                                        timestamp: current_epoch(),
                                        server_id,
                                        magic: Magic::new(),
                                        #[cfg(feature = "mcpe")]
                                        motd,
                                    };

                                    send_packet_to_socket(&socket, resp.into(), origin).await;
                                    continue;
                                }
                                OfflinePacket::OpenConnectRequest(mut pk) => {
                                    if !versions.contains(&pk.protocol) {
                                        let resp = IncompatibleProtocolVersion {
                                            protocol: pk.protocol,
                                            magic: Magic::new(),
                                            server_id,
                                        };

                                        rakrs_debug!("[{}] Sent ({}) which is invalid RakNet protocol. Version is incompatible with server.", pk.protocol, to_address_token(*&origin));

                                        send_packet_to_socket(&socket, resp.into(), origin).await;
                                        continue;
                                    }

                                    rakrs_debug!(
                                        true,
                                        "[{}] Client requested Mtu Size: {}",
                                        to_address_token(*&origin),
                                        pk.mtu_size
                                    );

                                    if pk.mtu_size > MAX_ACCEPTED_MTU_SIZE {
                                        rakrs_debug!(
                                            true,
                                            "[{}] Client requested Mtu Size: {} which is larger than the maximum allowed size of {}",
                                            to_address_token(*&origin),
                                            pk.mtu_size,
                                            MAX_ACCEPTED_MTU_SIZE
                                        );
                                        pk.mtu_size = MAX_ACCEPTED_MTU_SIZE;
                                    }

                                    let resp = OpenConnectReply {
                                        server_id,
                                        // RakNet-level encryption isn't implemented - `security: false`
                                        // is correct as-is, not a stub. Minecraft Bedrock clients (this
                                        // crate's only real consumer, via Geyser) don't request or need
                                        // it: Bedrock's own encryption handshake happens at the game
                                        // protocol layer above RakNet, not through this flag.
                                        security: false,
                                        magic: Magic::new(),
                                        // Echoes the client's requested (and clamped) MTU size rather
                                        // than a server-configured preference. Deferred: no driving use
                                        // case yet for a server that wants a different MTU than what the
                                        // client asks for, and `Listener` has no builder/config surface
                                        // to hang a new option off without a concrete requirement.
                                        mtu_size: pk.mtu_size,
                                    };
                                    send_packet_to_socket(&socket, resp.into(), origin).await;
                                    continue;
                                }
                                OfflinePacket::SessionInfoRequest(pk) => {
                                    let resp = SessionInfoReply {
                                        server_id,
                                        client_address: origin,
                                        magic: Magic::new(),
                                        mtu_size: pk.mtu_size,
                                        security: false,
                                    };

                                    // This is a valid packet, let's check if a session exists, if not, we should create it.
                                    // Event if the connection is only in offline mode.
                                    let mut sessions = connections.lock().await;

                                    if !sessions.contains_key(&origin) {
                                        rakrs_debug!(true, "Creating new session for {}", origin);
                                        let meta = ConnMeta::new(0);
                                        let (net_send, net_recv) = bounded::<Vec<u8>>(100000);
                                        let connection =
                                            Connection::new(origin, &socket, net_recv, client_close_send.clone(), pk.mtu_size).await;
                                        rakrs_debug!(true, "Created Session for {}", origin);

                                        // Grab a handle to the connection's live send queue before it's
                                        // moved into the connection communicator below, so later
                                        // `SessionInfoRequest` retries (MTU discovery) can update it.
                                        let send_queue = connection.send_queue_handle();

                                        // Add the connection to the available connections list.
                                        // we're using the name "sessions" here to differeniate
                                        // for some reason the reciever likes to be dropped, so we're saving it here.
                                        sessions.insert(origin, (meta, net_send, send_queue));

                                        // notify the connection communicator
                                        if let Err(err) = send_comm.send(connection).await {
                                            let connection = err.0;
                                            // there was an error, and we should terminate this connection immediately.
                                            rakrs_debug!("[{}] Error while communicating with internal connection channel! Connection withdrawn.", to_address_token(connection.address));
                                            sessions.remove(&origin);
                                            continue;
                                        }
                                    }

                                    // Update the session's tracked mtuSize, and propagate it into the
                                    // connection's live send queue. A client may retry `SessionInfoRequest`
                                    // during MTU discovery with a smaller, final value than the one used to
                                    // create the connection; if the send queue keeps using the stale, larger
                                    // MTU, outgoing fragments get sized too large for the client's own receive
                                    // buffer and are silently truncated by the OS, corrupting reassembly.
                                    let session = sessions.get_mut(&origin).unwrap();
                                    session.0.mtu_size = pk.mtu_size;
                                    session.2.write().await.set_mtu_size(pk.mtu_size);
                                    rakrs_debug!(
                                        true,
                                        "[{}] Updated mtu size to {}",
                                        to_address_token(origin),
                                        pk.mtu_size
                                    );

                                    // let (resp_tx, resp_rx) = oneshot::channel::<ServerEventResponse>();

                                    // if let Err(_) = timeout(Duration::from_millis(5), resp_rx).await {
                                    //     rakrs_debug!(
                                    //         "[{}] Failed to update mtu size with the client!",
                                    //         to_address_token(origin)
                                    //     );
                                    // }

                                    // if let Err(_) = send_evt.send((ServerEvent::SetMtuSize(pk.mtu_size), resp_tx))
                                    //     .await
                                    // {
                                    //     rakrs_debug!(
                                    //         "[{}] Failed to update mtu size with the client!",
                                    //         to_address_token(origin)
                                    //     );
                                    // }

                                    send_packet_to_socket(&socket, resp.into(), origin).await;
                                    continue;
                                }
                                _ => {
                                    rakrs_debug!(
                                        "[{}] Received invalid packet!",
                                        to_address_token(*&origin)
                                    );
                                }
                            }
                        }

                        // Packet may be valid, but we'll let the connection decide this
                        let mut sessions = connections.lock().await;
                        if sessions.contains_key(&origin) {
                            if let Err(_) = sessions[&origin].1.send(buf[..length].to_vec()).await {
                                rakrs_debug!(true, "[{}] Failed when handling recieved packet! Could not pass over to internal connection, the channel might be closed! (Removed the connection)", to_address_token(*&origin));
                                sessions.remove(&origin);
                            }
                        }
                        drop(sessions);
                    };
                }

                #[cfg(feature = "async_std")]
                select! {
                    _ = closer.wait().fuse() => {
                        rakrs_debug!(true, "[SERVER] [NETWORK] Server has recieved the shutdown notification!");
                        break;
                    }
                    recv = socket.recv_from(&mut buf).fuse() => {
                       recv_body!(recv);
                    }
                }

                #[cfg(feature = "async_tokio")]
                select! {
                    _ = closer.wait() => {
                        rakrs_debug!(true, "[SERVER] [NETWORK] Server has recieved the shutdown notification!");
                        break;
                    }
                    recv = socket.recv_from(&mut buf) => {
                        recv_body!(recv);
                    }
                }
            }
        });

        task::spawn(async move {
            // here we loop and recv from the client_close_recv channel
            // and remove the connection from the hashmap
            loop {
                #[cfg(feature = "async_std")]
                select! {
                    _ = closer2.wait().fuse() => {
                        rakrs_debug!(true, "[SERVER] [Cleanup] Server has recieved the shutdown notification!");
                        break;
                    }
                    addr = client_close_recv.recv().fuse() => {
                        if let Ok(addr) = addr {
                            rakrs_debug!(true, "[SERVER] [Cleanup] Removing connection for {}", to_address_token(addr));
                            let mut c = connections2.lock().await;
                            c.remove(&addr);
                            drop(c);
                        }
                    }
                }

                #[cfg(feature = "async_tokio")]
                select! {
                    _ = closer2.wait() => {
                        rakrs_debug!(true, "[SERVER] [Cleanup] Server has recieved the shutdown notification!");
                        break;
                    }
                    addr = client_close_recv.recv() => {
                        if let Some(addr) = addr {
                            rakrs_debug!(true, "[SERVER] [Cleanup] Removing connection for {}", to_address_token(addr));
                            let mut c = connections2.lock().await;
                            c.remove(&addr);
                            drop(c);
                        }
                    }
                }
            }
        });

        return Ok(());
    }

    // pub async fn recv_event(&self) -> Result<(ServerEvent, oneshot::Sender<ServerEventResponse>), ServerError> {
    //     if !self.serving {
    //         Err(ServerError::NotListening)
    //     } else {
    //         let mut recvr = self.recv_evnt.lock().await;
    //         tokio::select! {
    //             receiver = recvr.recv() => {
    //                 match receiver {
    //                     Some(c) => Ok(c),
    //                     None => Err(ServerError::Killed)
    //                 }
    //             },
    //             _ = self.closer.acquire() => {
    //                 Err(ServerError::Killed)
    //             }
    //         }
    //     }
    // }

    /// This method is used to accept a connection, this will block until a connection is available.
    /// You can only call this method once both [`Listener::bind`] AND [`Listener::start`] have. This function
    /// is used to recieve and accept connections. Alternatively, you can refuse a connection
    /// by dropping it when you accept it.
    ///
    /// [`Listener::bind`]: struct.Listener.html#method.bind
    /// [`Listener::start`]: struct.Listener.html#method.start
    ///
    /// <div class="warning-2">
    ///     <strong>Warning:</strong>
    ///     <p>
    ///         This method will block until a connection is available, this is not recommended to be used
    ///         in the main thread, instead you should use a task or future to handle connections.
    ///     </p>
    /// </div>
    ///
    /// ## Example
    /// ```rust ignore
    /// use rak_rs::server::Listener;
    /// use rak_rs::Connection;
    ///
    /// #[async_std::main]
    /// async fn main() {
    ///     let mut server = Listener::bind("0.0.0.0:19132").await.unwrap();
    ///     server.start().await.unwrap();
    ///
    ///     loop {
    ///         let conn = server.accept().await;
    ///         async_std::task::spawn(handle(conn.unwrap()));
    ///     }
    /// }
    ///
    /// async fn handle(mut conn: Connection) {
    ///    loop {
    ///         let packet = conn.recv().await;
    ///         println!("Received a packet! {:?}", packet);
    ///    }
    /// }
    /// ```
    pub async fn accept(&mut self) -> Result<Connection, ServerError> {
        if !self.serving {
            Err(ServerError::NotListening)
        } else {
            let receiver = self.recv_comm.recv().await;
            return match receiver {
                #[cfg(feature = "async_std")]
                Ok(c) => Ok(c),
                #[cfg(feature = "async_std")]
                Err(_) => Err(ServerError::Killed),
                #[cfg(feature = "async_tokio")]
                Some(c) => Ok(c),
                #[cfg(feature = "async_tokio")]
                None => Err(ServerError::Killed),
            };
        }
    }

    /// Stops the Listener, effectively closing the socket and stopping the server.
    /// This will also close all connections, and prevent any new connections from being accepted,
    /// until [`Listener::start`] is called again.
    ///
    /// [`Listener::start`]: struct.Listener.html#method.start
    pub async fn stop(&mut self) -> Result<(), ServerError> {
        self.closed.notify().await;
        // self.cleanup.notified().await;

        self.sock = None;
        self.serving = false;

        Ok(())
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        if self.serving {
            futures_executor::block_on(self.stop()).unwrap();
        }
    }
}

async fn send_packet_to_socket(socket: &Arc<UdpSocket>, packet: RakPacket, origin: SocketAddr) {
    if let Err(e) = socket
        .send_to(&mut packet.write_to_bytes().unwrap().as_slice(), origin)
        .await
    {
        rakrs_debug!(
            "[{}] Failed sending payload to socket! {}",
            to_address_token(origin),
            e
        );
    }
}

pub(crate) fn current_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}
