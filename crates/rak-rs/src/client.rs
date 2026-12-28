//! The client side: finds an MTU that gets through, then opens a connection.
//!
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/client/RakClientOfflineHandler.java
//! Ported from: org/cloudburstmc/netty/channel/raknet/config/DefaultRakClientConfig.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/handler/codec/raknet/client/RakClientOfflineHandler.java

use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use bytes::{Buf, BufMut, Bytes, BytesMut};
use tokio::net::UdpSocket;
use tokio::sync::oneshot;
use tokio::time::{interval, timeout, Interval};
use tracing::trace;

use crate::connection::{client, Connection, DisconnectReason, Phase};
use crate::protocol::{
    id, ip_header_size, offline, write_address, Malformed, ReadExt, MAGIC, MAXIMUM_MTU, MINIMUM_MTU, PROTOCOL_VERSION,
    SESSION_TIMEOUT, UDP_HEADER_SIZE,
};

/// Requests of one size before a smaller one is tried.
const ATTEMPTS_PER_MTU: usize = 4;

#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("the server did not answer in time")]
    TimedOut,
    /// What the server, or this side, ended the attempt with.
    #[error("the connection was refused: {0:?}")]
    Refused(DisconnectReason),
    #[error("the server sent something broken: {0}")]
    Malformed(#[from] Malformed),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// How to connect to a server.
#[derive(Debug, Clone)]
pub struct Client {
    pub protocol_version: u8,
    pub guid: u64,
    /// Sizes to try, the largest first.
    pub mtu_sizes: Vec<u16>,
    pub connect_timeout: Duration,
    pub time_between_attempts: Duration,
    /// How often the server may turn it away before it gives up.
    pub max_denials: u32,
}

impl Default for Client {
    fn default() -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            guid: rand::random(),
            mtu_sizes: vec![MAXIMUM_MTU, 1200, MINIMUM_MTU],
            connect_timeout: SESSION_TIMEOUT,
            time_between_attempts: Duration::from_secs(1),
            max_denials: 10,
        }
    }
}

/// What the first reply of a server says.
struct Agreed {
    mtu: u16,
    cookie: Option<u32>,
}

impl Client {
    pub async fn connect(&self, server: SocketAddr) -> Result<Connection, ConnectError> {
        let any = if server.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
        let socket = UdpSocket::bind(SocketAddr::new(any, 0)).await?;
        #[cfg(windows)]
        geyserite_windows::network::ignore_unreachable(&socket)?;
        let mut denied = None;
        match timeout(self.connect_timeout, self.handshake(Arc::new(socket), server, &mut denied)).await {
            Ok(result) => result,
            // Rather say why the server refused than that it was too late then
            Err(_) => Err(denied.map_or(ConnectError::TimedOut, ConnectError::Refused)),
        }
    }

    async fn handshake(
        &self,
        socket: Arc<UdpSocket>,
        server: SocketAddr,
        denied: &mut Option<DisconnectReason>,
    ) -> Result<Connection, ConnectError> {
        let mtu = self.offline_handshake(&socket, server, denied).await?;
        let (done, is_done) = oneshot::channel();
        let phase = Phase::ClientHandshake { guid: self.guid, done: Some(done) };
        let (connection, runner) = client(socket, server, mtu, phase);
        tokio::spawn(runner.run());
        match is_done.await {
            Ok(()) => Ok(connection),
            Err(_) => Err(ConnectError::Refused(connection.wait_closed().await)),
        }
    }

    /// Returns the MTU both sides agreed on.
    async fn offline_handshake(
        &self,
        socket: &UdpSocket,
        server: SocketAddr,
        denied: &mut Option<DisconnectReason>,
    ) -> Result<u16, ConnectError> {
        let mut retry: Interval = interval(self.time_between_attempts);
        let mut attempts = 0;
        let mut denials = 0;
        let mut agreed: Option<Agreed> = None;
        let mut buffer = [0; 2048];
        loop {
            let received = tokio::select! {
                _ = retry.tick() => {
                    let request = match &agreed {
                        Some(agreed) => self.second_request(server, agreed),
                        None => {
                            attempts += 1;
                            self.first_request(server, (attempts - 1) / ATTEMPTS_PER_MTU)
                        }
                    };
                    send(socket, &request, server).await;
                    continue;
                }
                received = socket.recv_from(&mut buffer) => received,
            };
            let mut reply = match received {
                Ok((length, from)) if from == server => Bytes::copy_from_slice(&buffer[..length]),
                Ok(_) => continue,
                Err(error) => {
                    trace!("Could not receive a RakNet reply: {error}");
                    tokio::time::sleep(Duration::from_millis(10)).await;
                    continue;
                }
            };
            let Ok(packet) = reply.u8() else { continue };
            if packet == id::INCOMPATIBLE_PROTOCOL_VERSION {
                return Err(ConnectError::Refused(DisconnectReason::IncompatibleProtocolVersion));
            }
            if !reply.starts_with(&MAGIC) {
                // The session can already have begun for the server. Java gives up here, although the reply that is
                // missing only has to be asked for again.
                continue;
            }
            reply.advance(MAGIC.len());
            let denial = match packet {
                id::OPEN_CONNECTION_REPLY_1 => {
                    *denied = None;
                    reply.u64()?; // GUID of the server
                    let cookie = if reply.u8()? != 0 { Some(reply.u32()?) } else { None };
                    let mtu = valid_mtu(reply.u16()?)?;
                    let next = agreed.insert(Agreed { mtu, cookie });
                    send(socket, &self.second_request(server, next), server).await;
                    continue;
                }
                id::OPEN_CONNECTION_REPLY_2 => {
                    reply.u64()?; // GUID of the server
                    reply.address()?; // Of this client
                    let mtu = valid_mtu(reply.u16()?)?;
                    if reply.u8()? != 0 {
                        return Err(Malformed("the server asks for the security RakNet has no use for here").into());
                    }
                    return Ok(mtu);
                }
                id::ALREADY_CONNECTED => DisconnectReason::AlreadyConnected,
                id::NO_FREE_INCOMING_CONNECTIONS => DisconnectReason::NoFreeIncomingConnections,
                id::IP_RECENTLY_CONNECTED => DisconnectReason::IpRecentlyConnected,
                _ => continue,
            };
            // May have been for a moment only, so the next attempt asks again
            *denied = Some(denial);
            denials += 1;
            if denials >= self.max_denials {
                return Err(ConnectError::Refused(denial));
            }
        }
    }

    fn first_request(&self, server: SocketAddr, size: usize) -> BytesMut {
        let mtu = self.mtu_sizes.get(size).or(self.mtu_sizes.last()).copied().unwrap_or(MINIMUM_MTU);
        let mut request = offline(id::OPEN_CONNECTION_REQUEST_1);
        request.put_u8(self.protocol_version);
        // Padded to the MTU, to see whether it gets through
        request.resize(usize::from(mtu) - ip_header_size(server.ip()) - UDP_HEADER_SIZE, 0);
        request
    }

    fn second_request(&self, server: SocketAddr, agreed: &Agreed) -> BytesMut {
        let mut request = offline(id::OPEN_CONNECTION_REQUEST_2);
        if let Some(cookie) = agreed.cookie {
            request.put_u32(cookie);
            request.put_u8(0); // No challenge
        }
        write_address(&mut request, server);
        request.put_u16(agreed.mtu);
        request.put_u64(self.guid);
        request
    }
}

async fn send(socket: &UdpSocket, request: &[u8], server: SocketAddr) {
    if let Err(error) = socket.send_to(request, server).await {
        // It is sent again until the server answers
        trace!("Could not send a RakNet request: {error}");
    }
}

fn valid_mtu(mtu: u16) -> Result<u16, Malformed> {
    if (MINIMUM_MTU..=MAXIMUM_MTU).contains(&mtu) {
        Ok(mtu)
    } else {
        Err(Malformed("an MTU out of range"))
    }
}
