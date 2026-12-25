use crate::client::discovery;
use crate::client::discovery::DiscoveryStatus;
use crate::client::discovery::MtuDiscovery;
use crate::client::util::send_packet;
use crate::protocol::packet::offline::{SessionInfoReply, SessionInfoRequest};
use crate::protocol::Magic;
use crate::rakrs_debug;
#[cfg(feature = "async_std")]
use async_std::{future::timeout, net::UdpSocket};
use binary_util::interfaces::Reader;
use binary_util::io::ByteReader;
use std::sync::Arc;
use std::time::Duration;
#[cfg(feature = "async_tokio")]
use tokio::{net::UdpSocket, time::timeout};

#[macro_export]
macro_rules! match_ids {
    ($socket: expr, $timeout: expr, $($ids: expr),*) => {
        {
            let mut recv_buf: [u8; 2048] = [0; 2048];
            let mut tries: u8 = 0;
            let ids = vec![$($ids),*];
            let mut pk: Option<Vec<u8>> = None;

            'try_conn: loop {
                if (tries >= 5) {
                    break;
                }

                let len: usize;
                let send_result = timeout(
                    Duration::from_secs($timeout),
                    $socket.recv(&mut recv_buf)
                ).await;

                if (send_result.is_err()) {
                    rakrs_debug!(true, "[CLIENT] Failed to receive packet from server! Is it offline?");
                    break 'try_conn;
                }

                match send_result.unwrap() {
                    Err(e) => {
                        tries += 1;
                        rakrs_debug!(true, "[CLIENT] Failed to receive packet from server! {}", e);
                        continue;
                    },
                    Ok(l) => len = l
                };

                crate::rakrs_debug_buffers!(true, "[annon]\n {:?}", &recv_buf[..len]);

                // rakrs_debug!(true, "[CLIENT] Received packet from server: {:x?}", &recv_buf[..len]);

                if ids.contains(&recv_buf[0]) {
                    pk = Some(recv_buf[..len].to_vec());
                    break 'try_conn;
                }
            }

            pk
        }
    };
}

macro_rules! expect_reply {
    ($socket: expr, $reply: ty, $timeout: expr) => {{
        let mut recv_buf: [u8; 2048] = [0; 2048];
        let mut tries: u8 = 0;
        let mut pk: Option<$reply> = None;

        loop {
            if (tries >= 5) {
                break;
            }

            let len: usize;
            let send_result =
                timeout(Duration::from_secs($timeout), $socket.recv(&mut recv_buf)).await;

            if (send_result.is_err()) {
                rakrs_debug!(
                    true,
                    "[CLIENT] Failed to receive packet from server! Is it offline?"
                );
                break;
            }

            match send_result.unwrap() {
                Err(_) => {
                    tries += 1;
                    continue;
                }
                Ok(l) => len = l,
            };

            // rakrs_debug!(true, "[CLIENT] Received packet from server: {:x?}", &recv_buf[..len]);
            crate::rakrs_debug_buffers!(true, "[annon]\n {:?}", &recv_buf[..len]);

            let mut reader = ByteReader::from(&recv_buf[1..len]);
            if let Ok(packet) = <$reply>::read(&mut reader) {
                pk = Some(packet);
                break;
            } else {
                rakrs_debug!(true, "[CLIENT] Failed to parse packet!");
            }
        }

        pk
    }};
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HandshakeStatus {
    Created,
    Opening,
    SessionOpen,
    Failed,
    FailedMtuDiscovery,
    FailedNoSessionReply,
    IncompatibleVersion,
    Completed,
}

impl std::fmt::Display for HandshakeStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                HandshakeStatus::Created => "Handshake created",
                HandshakeStatus::Opening => "Opening handshake",
                HandshakeStatus::SessionOpen => "Session open",
                HandshakeStatus::Failed => "Handshake failed",
                HandshakeStatus::FailedMtuDiscovery => "MTU discovery failed",
                HandshakeStatus::FailedNoSessionReply => "No session reply",
                HandshakeStatus::IncompatibleVersion => "Incompatible version",
                HandshakeStatus::Completed => "Handshake completed",
            }
        )
    }
}

/// Finds the MTU and opens a session on the server. Returns the MTU.
pub(crate) async fn open_session(
    socket: &Arc<UdpSocket>,
    id: i64,
    version: u8,
    mtu: u16,
    seconds: u16,
) -> Result<u16, HandshakeStatus> {
    let meta = discovery::MtuDiscoveryMeta { id, version, mtu, timeout: seconds };
    let mtu = match MtuDiscovery::new(socket.clone(), meta).await {
        DiscoveryStatus::Discovered(mtu) => mtu,
        DiscoveryStatus::IncompatibleVersion => return Err(HandshakeStatus::IncompatibleVersion),
        _ => return Err(HandshakeStatus::FailedMtuDiscovery),
    };

    let request = SessionInfoRequest {
        magic: Magic::new(),
        address: socket.peer_addr().map_err(|_| HandshakeStatus::Failed)?,
        mtu_size: mtu,
        client_id: id,
    };
    if !send_packet(socket, request.into()).await {
        return Err(HandshakeStatus::Failed);
    }
    let reply = expect_reply!(socket, SessionInfoReply, seconds.into());
    match reply {
        None => Err(HandshakeStatus::FailedNoSessionReply),
        Some(reply) if reply.mtu_size != mtu => Err(HandshakeStatus::Failed),
        Some(_) => Ok(mtu),
    }
}
