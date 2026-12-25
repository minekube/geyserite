//! This module contains the client implementation of RakNet.
//! This module allows you to connect to a RakNet server, and
//! send and receive packets. This is the bare-bones implementation
//! for a RakNet client.
//!
//! # Getting Started
//! Connecting to a server is extremely easy with `rak-rs`, and can be done in a few lines of code.
//! In the following example we connect to `my_server.net:19132` and send a small packet, then wait
//! for a response, then close the connection when we're done.
//!
//! ```rust ignore
//! use rak_rs::client::{Client, DEFAULT_MTU};
//!
//! #[async_std::main]
//! async fn main() {
//!     let version: u8 = 10;
//!     let mut client = Client::new(version, DEFAULT_MTU);
//!
//!     if let Err(_) = client.connect("my_server.net:19132").await {
//!         println!("Failed to connect to server!");
//!         return;
//!     }
//!
//!     println!("Connected to server!");
//!
//!     client.send_ord(vec![254, 0, 1, 1], Some(1));
//!
//!     loop {
//!         let packet = client.recv().await.unwrap();
//!         println!("Received a packet! {:?}", packet);
//!         break;
//!     }
//!
//!     client.close().await;
//! }
//! ```
pub mod discovery;
pub mod handshake;
pub(crate) mod util;

use std::{net::SocketAddr, sync::Arc, time::Duration};

#[cfg(feature = "async_std")]
use async_std::{
    channel::{bounded, Receiver, RecvError},
    future::timeout,
    net::UdpSocket,
    task::{self, JoinHandle},
};

use binary_util::interfaces::{Reader, Writer};
use binary_util::io::ByteReader;
use bytes::Bytes;

#[cfg(feature = "async_tokio")]
use tokio::{
    net::UdpSocket,
    sync::mpsc::{channel as bounded, Receiver},
    task::{self, JoinHandle},
    time::timeout,
};

#[cfg(feature = "async_tokio")]
use crate::connection::RecvError;

use crate::{
    connection::{
        peer::{Peer, Role},
        state::ConnectionState,
        DATAGRAM_CAPACITY, MESSAGE_CAPACITY,
    },
    error::client::ClientError,
    protocol::{
        packet::{
            offline::{OfflinePacket, UnconnectedPing},
            RakPacket,
        },
        reliability::Reliability,
        Magic,
    },
    rakrs_debug,
    server::{current_epoch, PossiblySocketAddr},
};

#[cfg(feature = "mcpe")]
use crate::protocol::mcpe::UnconnectedPong;
#[cfg(not(feature = "mcpe"))]
use crate::protocol::packet::offline::UnconnectedPong;

pub const DEFAULT_MTU: u16 = 1400;

use self::handshake::HandshakeStatus;

/// This is the client implementation of RakNet.
/// This struct includes a few designated methods for sending and receiving packets.
/// - [`Client::send_ord()`] - Sends a packet with the [`Reliability::ReliableOrd`] reliability.
/// - [`Client::send_seq()`] - Sends a packet with the [`Reliability::ReliableSeq`] reliability.
/// - [`Client::send()`] - Sends a packet with a custom reliability.
///
/// # Ping Example
/// This is a simple example of how to use the client, this example will ping a server and print the latency.
/// ```rust ignore
/// use rak_rs::client::{Client, DEFAULT_MTU};
/// use std::net::UdpSocket;
/// use std::sync::Arc;
///
/// #[async_std::main]
/// async fn main() {
///     let mut socket = UdpSocket::bind("my_cool_server.net:19193").unwrap();
///     let socket_arc = Arc::new(socket);
///     if let Ok(pong) = Client::ping(socket).await {
///         println!("Latency: {}ms", pong.pong_time - pong.ping_time);
///     }
/// }
/// ```
///
/// # Implementation Example
/// In the following example we connect to `my_server.net:19132` and send a small packet, then wait
/// for a response, then close the connection when we're done.
///
/// ```rust ignore
/// use rak_rs::client::{Client, DEFAULT_MTU};
///
/// #[async_std::main]
/// async fn main() {
///     let version: u8 = 10;
///     let mut client = Client::new(version, DEFAULT_MTU);
///
///     if let Err(_) = client.connect("my_server.net:19132").await {
///         println!("Failed to connect to server!");
///         return;
///     }
///
///     println!("Connected to server!");
///
///     client.send_ord(vec![254, 0, 1, 1], Some(1));
///
///     loop {
///         let packet = client.recv().await.unwrap();
///         println!("Received a packet! {:?}", packet);
///         break;
///     }
///
///     client.close().await;
/// }
/// ```
///
/// [`Client::send_ord()`]: crate::client::Client::send_ord
/// [`Client::send_seq()`]: crate::client::Client::send_seq
/// [`Client::send()`]: crate::client::Client::send
pub struct Client {
    /// The connection, once there is one.
    peer: Option<Arc<Peer>>,
    /// The messages of the server.
    messages: Option<Receiver<Bytes>>,
    /// The tasks that read the socket and run the connection.
    tasks: Vec<JoinHandle<()>>,
    /// This is the time it takes to timeout during handshaking.
    handshake_timeout: u16,
    /// The maximum packet size that can be sent to the server.
    mtu: u16,
    /// The RakNet version of the client.
    version: u8,
    /// The internal client id of the client.
    id: u64,
}

impl Client {
    /// Creates a new client.
    /// > Note: This does not start a connection. You must use [Client::connect()] to start a connection.
    ///
    /// # Example
    /// ```rust ignore
    /// use rak_rs::client::Client;
    ///
    /// let mut client = Client::new(10, 1400);
    /// ```
    ///
    /// [Client::connect()]: crate::client::Client::connect
    pub fn new(version: u8, mtu: u16) -> Self {
        Self {
            peer: None,
            messages: None,
            tasks: Vec::new(),
            handshake_timeout: 5,
            mtu,
            version,
            id: rand::random::<u64>(),
        }
    }

    /// Changes the amount of time it takes to timeout during handshaking. (in seconds)
    /// This is set to 5s by default.
    pub fn with_handshake_timeout(mut self, timeout: u16) -> Self {
        self.handshake_timeout = timeout;
        self
    }

    /// This method should be used after [`Client::new()`] to start the connection.
    /// This method will start the connection, and will return a [`ClientError`] if the connection fails.
    ///
    /// # Example
    /// ```rust ignore
    /// use rak_rs::client::Client;
    ///
    /// #[async_std::main]
    /// async fn main() {
    ///     let mut client = Client::new(10, 1400);
    ///     if let Err(_) = client.connect("my_server.net:19132").await {
    ///         println!("Failed to connect to server!");
    ///         return;
    ///     }
    /// }
    /// ```
    ///
    /// [`Client::new()`]: crate::client::Client::new
    pub async fn connect<Addr: for<'a> Into<PossiblySocketAddr<'a>>>(
        &mut self,
        addr: Addr,
    ) -> Result<(), ClientError> {
        if self.get_state().await.is_available() {
            return Err(ClientError::AlreadyOnline);
        }

        let addrr: PossiblySocketAddr = addr.into();
        let address: SocketAddr = match addrr.to_socket_addr() {
            Some(a) => a,
            None => {
                rakrs_debug!("Invalid address provided");
                return Err(ClientError::AddrBindErr);
            }
        };

        let sock = match UdpSocket::bind("0.0.0.0:0").await {
            Ok(s) => s,
            Err(e) => {
                rakrs_debug!("Failed to bind to address: {}", e);
                return Err(ClientError::Killed);
            }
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

        rakrs_debug!(
            true,
            "[CLIENT] Attempting to connect to address: {}",
            address
        );

        let res = timeout(Duration::from_secs(5), sock.connect(address)).await;

        if res.is_err() {
            rakrs_debug!("[CLIENT] Failed to connect to address");
            return Err(ClientError::Killed);
        }

        let socket = Arc::new(sock);
        Self::internal_ping(socket.clone()).await?;
        let handshake = handshake::open_session(&socket, self.id as i64, self.version, self.mtu, self.handshake_timeout);
        let mtu = handshake.await.map_err(ClientError::HandshakeError)?;

        let peer = Peer::new(address, socket.clone(), mtu, Role::Client);
        let (datagram_sender, datagrams) = bounded(DATAGRAM_CAPACITY);
        let (message_sender, messages) = bounded(MESSAGE_CAPACITY);
        self.tasks.push(task::spawn(async move {
            let mut buf = [0; 2048];
            loop {
                let Ok(length) = socket.recv(&mut buf).await else { continue };
                if datagram_sender.send(Bytes::copy_from_slice(&buf[..length])).await.is_err() {
                    break; // The connection is over
                }
            }
        }));
        task::spawn(peer.clone().run(datagrams, message_sender));

        let failed = ClientError::HandshakeError(HandshakeStatus::Failed);
        peer.request_connection(self.id as i64).await.map_err(|_| failed)?;
        let connected = async {
            while peer.state() == ConnectionState::Unidentified {
                pause(Duration::from_millis(5)).await;
            }
            peer.state()
        };
        let connected = timeout(Duration::from_secs(self.handshake_timeout.into()), connected).await;
        if connected != Ok(ConnectionState::Connected) {
            peer.close();
            return Err(failed);
        }
        self.peer = Some(peer);
        self.messages = Some(messages);
        Ok(())
    }

    /// The most recently measured round trip time to the server, in milliseconds.
    /// This is `0` until the first `ConnectedPong` has been received.
    pub fn rtt(&self) -> u64 {
        self.peer.as_ref().map_or(0, |peer| peer.rtt())
    }

    /// Closes the connection and tells the server, so that it need not wait for the timeout.
    pub async fn close(&self) {
        if let Some(peer) = &self.peer {
            peer.close();
        }
    }

    pub async fn send_ord(&self, buffer: &[u8], channel: u8) -> Result<(), ClientError> {
        self.send(buffer, Reliability::ReliableOrd, channel).await
    }

    pub async fn send_seq(&self, buffer: &[u8], channel: u8) -> Result<(), ClientError> {
        self.send(buffer, Reliability::ReliableSeq, channel).await
    }

    pub async fn send(&self, buffer: &[u8], reliability: Reliability, channel: u8) -> Result<(), ClientError> {
        self.send_message(buffer, reliability, channel, false).await
    }

    /// Sends a packet immediately, bypassing the send queue.
    /// This is useful for things like player login and responses, however is discouraged
    /// for general use, due to congestion control.
    pub async fn send_immediate(
        &self,
        buffer: &[u8],
        reliability: Reliability,
        channel: u8,
    ) -> Result<(), ClientError> {
        self.send_message(buffer, reliability, channel, true).await
    }

    async fn send_message(
        &self,
        buffer: &[u8],
        reliability: Reliability,
        channel: u8,
        immediate: bool,
    ) -> Result<(), ClientError> {
        let peer = self.peer.as_ref().ok_or(ClientError::NotListening)?;
        let message = Bytes::copy_from_slice(buffer);
        peer.send(message, reliability, channel, immediate).await.map_err(ClientError::SendError)
    }

    pub async fn recv(&mut self) -> Result<Vec<u8>, RecvError> {
        #[cfg(feature = "async_std")]
        let message = self.messages.as_mut().ok_or(RecvError)?.recv().await?;
        #[cfg(feature = "async_tokio")]
        let message = match &mut self.messages {
            Some(messages) => messages.recv().await.ok_or(RecvError::Closed)?,
            None => return Err(RecvError::Closed),
        };
        Ok(message.to_vec())
    }

    /// Pings a server and returns the latency via [`UnconnectedPong`].
    ///
    /// [`UnconnectedPong`]: crate::protocol::packet::offline::UnconnectedPong
    ///
    /// # Example
    /// ```rust ignore
    /// use rak_rs::client::Client;
    /// use std::sync::Arc;
    ///
    /// #[async_std::main]
    /// async fn main() {
    ///     if let Ok(pong) = Client::ping("zeqa.net:19132").await {
    ///         println!("Latency: {}ms", pong.pong_time - pong.ping_time);
    ///     }
    /// }
    /// ```
    pub async fn ping<I: for<'a> Into<PossiblySocketAddr<'a>>>(
        address: I,
    ) -> Result<UnconnectedPong, ClientError> {
        let a: PossiblySocketAddr = address.into();
        let address_r: Option<SocketAddr> = a.to_socket_addr();

        if address_r.is_none() {
            return Err(ClientError::AddrBindErr);
        }

        let socket = match UdpSocket::bind("0.0.0.0:0").await {
            Ok(s) => s,
            Err(_) => return Err(ClientError::AddrBindErr),
        };

        if let Err(e) = socket.connect(address_r.unwrap()).await {
            rakrs_debug!(
                true,
                "[CLIENT] Failed to connect to ({}): {}",
                address_r.unwrap(),
                e
            );
            return Err(ClientError::Reset);
        }

        let socket_arc = Arc::new(socket);

        return Self::internal_ping(socket_arc).await;
    }

    /// Pings a server and returns the latency via [`UnconnectedPong`].
    ///
    /// [`UnconnectedPong`]: crate::protocol::packet::offline::UnconnectedPong
    ///
    /// # Example
    /// ```rust ignore
    /// use rak_rs::client::Client;
    /// use std::sync::Arc;
    /// use async_std::net::UdpSocket;
    ///
    /// #[async_std::main]
    /// async fn main() {
    ///     let mut socket = UdpSocket::bind("my_cool_server.net:19193").unwrap();
    ///     let socket_arc = Arc::new(socket);
    ///     if let Ok(pong) = Client::ping(socket).await {
    ///         println!("Latency: {}ms", pong.pong_time - pong.ping_time);
    ///     }
    /// }
    /// ```
    pub(crate) async fn internal_ping(
        socket: Arc<UdpSocket>,
    ) -> Result<UnconnectedPong, ClientError> {
        let mut buf: [u8; 2048] = [0; 2048];
        let unconnected_ping = UnconnectedPing {
            timestamp: current_epoch(),
            magic: Magic::new(),
            client_id: rand::random::<i64>(),
        };

        if let Err(e) = socket
            .send(
                RakPacket::from(unconnected_ping.clone())
                    .write_to_bytes()
                    .unwrap()
                    .as_slice(),
            )
            .await
        {
            rakrs_debug!(true, "[CLIENT::PING]Failed to send ping packet!");
            rakrs_debug!(true, "[CLIENT::PING] Failed to send ping packet: {}", e);
            return Err(ClientError::ServerOffline);
        }

        loop {
            rakrs_debug!(true, "[CLIENT::PING] Waiting for pong packet...");
            if let Ok(recvd) = timeout(Duration::from_millis(10000), socket.recv(&mut buf)).await {
                match recvd {
                    Ok(l) => {
                        let mut reader = ByteReader::from(&buf[..l]);
                        let packet = match RakPacket::read(&mut reader) {
                            Ok(p) => p,
                            Err(_) => {
                                continue;
                            }
                        };

                        match packet {
                            RakPacket::Offline(offline) => match offline {
                                OfflinePacket::UnconnectedPong(pong) => {
                                    rakrs_debug!(true, "[CLIENT::PING] Received pong packet!");
                                    return Ok(pong);
                                }
                                _ => {
                                    rakrs_debug!(
                                        true,
                                        "[CLIENT::PING] Received unknown packet: {:?}",
                                        offline
                                    );
                                }
                            },
                            _ => {
                                rakrs_debug!(
                                    true,
                                    "[CLIENT::PING] Received unknown packet: {:?}",
                                    packet
                                );
                            }
                        }
                    }
                    Err(_) => {
                        rakrs_debug!(true, "[CLIENT::PING] Failed to recieve anything on netowrk channel, is there a sender?");
                        continue;
                    }
                }
            } else {
                rakrs_debug!(true, "[CLIENT::PING] Ping Failed, server did not respond!");
                return Err(ClientError::ServerOffline);
            }
        }
    }

    /// This should only be used when you need to verify that the client is still connected.
    /// Do not use this for anything else.
    pub async fn is_connected(&self) -> bool {
        self.get_state().await.is_connected()
    }

    /// Returns the current state of the client.
    /// Not to be confused with [`Client::is_connected()`].
    ///
    /// [`Client::is_connected()`]: crate::client::Client::is_connected
    pub async fn get_state(&self) -> ConnectionState {
        self.peer.as_ref().map_or(ConnectionState::Offline, |peer| peer.state())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if let Some(peer) = &self.peer {
            peer.close();
        }
        for task in self.tasks.drain(..) {
            #[cfg(feature = "async_std")]
            drop(task.cancel());
            #[cfg(feature = "async_tokio")]
            task.abort();
        }
    }
}

async fn pause(duration: Duration) {
    #[cfg(feature = "async_std")]
    task::sleep(duration).await;
    #[cfg(feature = "async_tokio")]
    tokio::time::sleep(duration).await;
}
