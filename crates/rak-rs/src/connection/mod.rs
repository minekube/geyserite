//! This module contains the logic to handle a connection or "peer" to the server.
//! This is used internally by the server, and is not intended to be used by the end user outside
//! of the server.
//!
//! This module contains the following:
//! - [`Connection`]: The connection struct, which is used to hold the connection state.
//! - [`ConnectionState`]: The connection state enum, which is used to hold the state of the connection.
//!
//! This module also contains the following submodules:
//! - [`state`]: The state submodule, which is used to handle the connection state.
//!
//! # Example
//! This is a snippet of code you would use after you've accepted a connection from the server with
//! [`Listener::accept()`].
//!
//! ```ignore
//! use rakrs::connection::Connection;
//!
//! async fn handle(mut conn: Connection) {
//!     loop {
//!         // get a packet sent from the client
//!         if let Ok(pk) = conn.recv().await {
//!             println!("Got a connection packet {:?} ", pk);
//!         }
//!
//!         if conn.is_closed() {
//!             conn.close().await;
//!             println!("Client disconnected!");
//!             break;
//!         }
//!     }
//! }
//! ```
//!
//! [`Listener::accept()`]: crate::server::Listener::accept
//! [`Connection`]: crate::connection::Connection
//! [`ConnectionState`]: crate::connection::state::ConnectionState
//! [`state`]: crate::connection::state
pub(crate) mod peer;
/// The order and reliability of one connection.
mod session;
pub mod state;
mod window;

use std::{net::SocketAddr, sync::Arc};

#[cfg(feature = "async_std")]
use async_std::{
    channel::{bounded, Receiver, RecvError, Sender},
    net::UdpSocket,
    sync::Mutex,
    task,
};
#[cfg(feature = "async_tokio")]
use tokio::{
    net::UdpSocket,
    sync::{
        mpsc::{channel as bounded, Receiver, Sender},
        Mutex,
    },
    task,
};
#[cfg(feature = "async_tokio")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RecvError {
    Closed,
    Timeout,
}
#[cfg(feature = "async_tokio")]
impl std::fmt::Display for RecvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecvError::Closed => write!(f, "RecvError: Channel is closed!"),
            RecvError::Timeout => write!(f, "RecvError: Timeout!"),
        }
    }
}

#[cfg(feature = "async_tokio")]
impl std::error::Error for RecvError {}

use bytes::Bytes;

use self::peer::{Peer, Role};
use crate::protocol::reliability::Reliability;

/// Datagrams of one peer that wait to be read. More are dropped, RakNet sends them again.
pub(crate) const DATAGRAM_CAPACITY: usize = 1024;
/// Messages of one peer that wait to be read. More close the connection.
pub(crate) const MESSAGE_CAPACITY: usize = 100_000;

/// Why a message was not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SendError {
    Closed,
    MessageTooLarge,
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SendError::Closed => "The connection is closed",
            SendError::MessageTooLarge => "The message is too large",
        })
    }
}

impl std::error::Error for SendError {}

/// Channel type for receiving network packets.
///
/// This is exposed to allow concurrent send/receive operations by
/// extracting the receive channel from the Connection.
pub type ConnNetChan = Arc<Mutex<Receiver<Bytes>>>;

/// A client that is connected to the server. It is closed when this is dropped.
///
/// - [`Connection::recv()`]: This is used to recieve packets from the client.
/// - [`Connection::send()`]: This is used to send packets to the client.
/// - [`Connection::close()`]: This is used to disconnect the client.
pub struct Connection {
    /// The address of the connection
    pub address: SocketAddr,
    peer: Arc<Peer>,
    messages: ConnNetChan,
}

impl Connection {
    /// Initializes a new Connection instance.
    ///
    /// `net` brings the datagrams of this client. `notifier` is told when the connection is over.
    pub async fn new(
        address: SocketAddr,
        socket: &Arc<UdpSocket>,
        net: Receiver<Bytes>,
        notifier: Arc<Sender<SocketAddr>>,
        mtu: u16,
    ) -> Self {
        let (sender, messages) = bounded(MESSAGE_CAPACITY);
        let peer = Peer::new(address, socket.clone(), mtu, Role::Server);
        let running = peer.clone();
        task::spawn(async move {
            running.run(net, sender).await;
            // Nobody needs to know once the listener is gone
            let _ = notifier.send(address).await;
        });
        Self { address, peer, messages: Arc::new(Mutex::new(messages)) }
    }

    pub(crate) fn peer(&self) -> Arc<Peer> {
        self.peer.clone()
    }

    /// This method is used to recieve packets from the client connection.
    /// Packets that are recieved here are packets sent by the peer expected
    /// to be handled by the server.
    pub async fn recv(&mut self) -> Result<Bytes, RecvError> {
        #[allow(unused_mut)]
        let mut messages = self.messages.lock().await;
        #[cfg(feature = "async_std")]
        return messages.recv().await;
        #[cfg(feature = "async_tokio")]
        return messages.recv().await.ok_or(RecvError::Closed);
    }

    pub fn is_closed(&self) -> bool {
        !self.peer.state().is_available()
    }

    /// Sends a message, reliable and in order. It waits for up to 10 ms to share a datagram with
    /// others, unless it is `immediate`. Those also ignore how much the client can take.
    pub async fn send(&self, buffer: &[u8], immediate: bool) -> Result<(), SendError> {
        self.send_bytes(Bytes::copy_from_slice(buffer), immediate).await
    }

    /// Like [`Connection::send`], without a copy.
    pub async fn send_bytes(&self, message: Bytes, immediate: bool) -> Result<(), SendError> {
        self.peer.send(message, Reliability::ReliableOrd, 0, immediate).await
    }

    /// Get a clone of the internal network receive channel.
    ///
    /// This allows receiving packets without holding a lock on the entire Connection,
    /// enabling concurrent send and receive operations.
    pub fn recv_channel(&self) -> ConnNetChan {
        self.messages.clone()
    }

    /// The most recently measured round trip time to this peer, in milliseconds.
    /// This is `0` until the first `ConnectedPong` has been received.
    pub fn rtt(&self) -> u64 {
        self.peer.rtt()
    }

    /// Bytes that wait until the client can take them.
    pub fn queued_bytes(&self) -> usize {
        self.peer.queued_bytes()
    }

    /// Says goodbye to the client and closes the connection.
    pub async fn close(&self) {
        self.peer.close();
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.peer.close();
    }
}
