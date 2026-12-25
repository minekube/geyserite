//! Runs the [`RakSession`] of one connection: its socket, its clock and RakNet's own messages.
//!
//! One task does all of that. Others only hold the lock for as long as it takes to queue a message,
//! nobody holds it while waiting for something.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[cfg(feature = "async_std")]
use async_std::{
    channel::{Receiver, Sender},
    future::timeout,
    net::UdpSocket,
};
#[cfg(feature = "async_tokio")]
use tokio::{
    net::UdpSocket,
    sync::mpsc::{Receiver, Sender},
    time::timeout,
};

use binary_util::interfaces::{Reader, Writer};
use bytes::Bytes;

use super::session::{Fault, RakSession};
use super::state::ConnectionState;
use super::SendError;
use crate::protocol::packet::online::{
    ConnectedPing, ConnectedPong, ConnectionAccept, ConnectionRequest, Disconnect, NewConnection, OnlinePacket,
};
use crate::protocol::reliability::Reliability;
use crate::rakrs_debug;
use crate::server::current_epoch;
use crate::util::to_address_token;

/// RakNet sends at least every 10 ms.
const FLUSH_INTERVAL: Duration = Duration::from_millis(10);
const PING_INTERVAL: u64 = 2_000;
const SESSION_TIMEOUT: u64 = 10_000;
/// Datagrams handled before the next flush gets its turn.
const DATAGRAMS_PER_TURN: usize = 128;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Server,
    Client,
}

pub(crate) struct Peer {
    address: SocketAddr,
    role: Role,
    socket: Arc<UdpSocket>,
    /// A socket that is connected to its peer refuses `send_to` on macOS
    connected_socket: bool,
    started: Instant,
    rtt: AtomicU64,
    inner: Mutex<Inner>,
}

struct Inner {
    session: RakSession,
    state: ConnectionState,
    last_received: u64,
    last_ping: u64,
}

impl Peer {
    pub fn new(address: SocketAddr, socket: Arc<UdpSocket>, mtu: u16, role: Role) -> Arc<Self> {
        Arc::new(Self {
            address,
            role,
            connected_socket: socket.peer_addr().is_ok(),
            socket,
            started: Instant::now(),
            rtt: AtomicU64::new(0),
            inner: Mutex::new(Inner {
                session: RakSession::new(datagram_size(mtu, address)),
                state: ConnectionState::Unidentified,
                last_received: 0,
                last_ping: 0,
            }),
        })
    }

    pub fn set_mtu(&self, mtu: u16) {
        self.lock().session.set_mtu(datagram_size(mtu, self.address));
    }

    pub fn state(&self) -> ConnectionState {
        self.lock().state
    }

    pub fn rtt(&self) -> u64 {
        self.rtt.load(Ordering::Relaxed)
    }

    pub fn queued_bytes(&self) -> usize {
        self.lock().session.queued_bytes()
    }

    /// Queues a message, or sends it right away if it is `immediate`.
    pub async fn send(
        &self,
        message: Bytes,
        reliability: Reliability,
        channel: u8,
        immediate: bool,
    ) -> Result<(), SendError> {
        let datagrams = {
            let mut inner = self.lock();
            if !inner.state.is_available() {
                return Err(SendError::Closed);
            }
            let sent = match immediate {
                true => inner.session.send_immediate(message, reliability, channel, self.now()),
                false => inner.session.send(message, reliability, channel),
            };
            sent.map_err(|_| SendError::MessageTooLarge)?;
            inner.session.take_datagrams()
        };
        self.write(datagrams).await;
        Ok(())
    }

    /// The first message of a client after the ones without a connection.
    pub async fn request_connection(&self, client_id: i64) -> Result<(), SendError> {
        let request = ConnectionRequest { client_id, time: current_epoch() as i64, security: false };
        self.send(encode(OnlinePacket::ConnectionRequest(request)), Reliability::Reliable, 0, true).await
    }

    /// Says goodbye. The task of this connection sends that and ends.
    pub fn close(&self) {
        let now = self.now();
        let mut inner = self.lock();
        if inner.state.is_available() {
            inner.state = ConnectionState::Disconnected;
            let goodbye = encode(OnlinePacket::Disconnect(Disconnect {}));
            // A message of one byte is never too large
            let _ = inner.session.send_immediate(goodbye, Reliability::Reliable, 0, now);
        }
    }

    /// Runs until the connection is closed. The user of the connection notices, as this owns the
    /// only sender of `messages`.
    pub async fn run(self: Arc<Self>, mut datagrams: Receiver<Bytes>, messages: Sender<Bytes>) {
        let mut next_flush = Instant::now();
        while self.state().is_available() {
            let wait = next_flush.saturating_duration_since(Instant::now());
            match timeout(wait, next(&mut datagrams)).await {
                Ok(Some(datagram)) => {
                    let mut received = self.receive(datagram, &messages);
                    for _ in 1..DATAGRAMS_PER_TURN {
                        let Ok(datagram) = datagrams.try_recv() else { break };
                        received = received.and_then(|()| self.receive(datagram, &messages));
                    }
                    if let Err(fault) = received {
                        self.fail(fault);
                    }
                }
                Ok(None) => self.close(), // The listener is gone
                Err(_) => {}
            }
            if Instant::now() >= next_flush {
                next_flush = Instant::now() + FLUSH_INTERVAL;
                self.flush();
            }
            let datagrams = self.lock().session.take_datagrams();
            self.write(datagrams).await;
        }
        // The goodbye, if someone else closed the connection
        let datagrams = self.lock().session.take_datagrams();
        self.write(datagrams).await;
    }

    fn flush(&self) {
        let now = self.now();
        let mut inner = self.lock();
        if now - inner.last_received >= SESSION_TIMEOUT {
            drop(inner);
            rakrs_debug!(true, "[{}] The connection timed out", to_address_token(self.address));
            return self.close();
        }
        if now - inner.last_ping > PING_INTERVAL {
            inner.last_ping = now;
            let ping = encode(OnlinePacket::ConnectedPing(ConnectedPing { time: current_epoch() as i64 }));
            let _ = inner.session.send_immediate(ping, Reliability::Unreliable, 0, now);
        }
        let flushed = inner.session.flush(now);
        drop(inner);
        if let Err(fault) = flushed {
            self.fail(fault);
        }
    }

    fn fail(&self, fault: Fault) {
        rakrs_debug!(true, "[{}] Closing the connection: {:?}", to_address_token(self.address), fault);
        self.close();
    }

    fn receive(&self, datagram: Bytes, messages: &Sender<Bytes>) -> Result<(), Fault> {
        let now = self.now();
        let mut inner = self.lock();
        inner.last_received = now;
        inner.session.receive(datagram, now)?;
        for message in inner.session.take_messages() {
            let Some(message) = self.handle(&mut inner, message, now) else { continue };
            // Messages that were acknowledged must not get lost. So many only pile up if nobody
            // reads them any more.
            if messages.try_send(message).is_err() {
                return Err(Fault::OrderingQueueTooLong);
            }
        }
        Ok(())
    }

    /// Answers RakNet's own messages and returns the others.
    fn handle(&self, inner: &mut Inner, message: Bytes, now: u64) -> Option<Bytes> {
        let Ok(packet) = OnlinePacket::read_from_slice(&message) else { return Some(message) };
        let answer = match packet {
            OnlinePacket::ConnectedPing(ping) => {
                let pong = ConnectedPong { ping_time: ping.time, pong_time: current_epoch() as i64 };
                (OnlinePacket::ConnectedPong(pong), Reliability::Unreliable)
            }
            OnlinePacket::ConnectedPong(pong) => {
                let rtt = (current_epoch() as i64 - pong.ping_time).max(0) as u64;
                self.rtt.store(rtt, Ordering::Relaxed);
                return None;
            }
            OnlinePacket::ConnectionRequest(request) if self.role == Role::Server => {
                inner.state = ConnectionState::Connecting;
                let internal_ids = (19132..=19136)
                    .map(|port| SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), port))
                    .collect();
                let accept = ConnectionAccept {
                    system_index: 0,
                    client_address: self.address,
                    internal_ids,
                    request_time: request.time,
                    timestamp: current_epoch() as i64,
                };
                (OnlinePacket::ConnectionAccept(accept), Reliability::Reliable)
            }
            OnlinePacket::ConnectionAccept(accept) if self.role == Role::Client => {
                inner.state = ConnectionState::Connected;
                let connection = NewConnection {
                    server_address: self.address,
                    system_address: vec![self.address; 10],
                    request_time: accept.request_time,
                    timestamp: accept.timestamp,
                };
                (OnlinePacket::NewConnection(connection), Reliability::Reliable)
            }
            OnlinePacket::NewConnection(_) if self.role == Role::Server => {
                inner.state = ConnectionState::Connected;
                return None;
            }
            OnlinePacket::Disconnect(_) | OnlinePacket::LostConnection(_) => {
                inner.state = ConnectionState::Disconnected;
                return None;
            }
            _ => return None,
        };
        let _ = inner.session.send_immediate(encode(answer.0), answer.1, 0, now);
        None
    }

    async fn write(&self, datagrams: Vec<Vec<u8>>) {
        for datagram in datagrams {
            let sent = match self.connected_socket {
                true => self.socket.send(&datagram).await,
                false => self.socket.send_to(&datagram, self.address).await,
            };
            if let Err(error) = sent {
                // Like any other lost datagram, it is sent again
                rakrs_debug!(true, "[{}] Failed to send: {}", to_address_token(self.address), error);
            }
        }
    }

    fn now(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The MTU without the headers of IP and UDP.
fn datagram_size(mtu: u16, address: SocketAddr) -> usize {
    usize::from(mtu.max(crate::protocol::MTU_MIN)) - 8 - if address.is_ipv6() { 40 } else { 20 }
}

fn encode(packet: OnlinePacket) -> Bytes {
    packet.write_to_bytes().expect("RakNet's own messages can be written").as_slice().to_vec().into()
}

async fn next(datagrams: &mut Receiver<Bytes>) -> Option<Bytes> {
    #[cfg(feature = "async_std")]
    return datagrams.recv().await.ok();
    #[cfg(feature = "async_tokio")]
    return datagrams.recv().await;
}
