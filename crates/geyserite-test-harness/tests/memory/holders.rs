//! `--holders 40`: so many connections each keep most of a login in the proxy that never gets complete
//!
//! Each is a RakNet client that sends one message, but its last part never arrives. They connect once the players
//! are in the game, and whoever has to leave comes back at once.

use rak_rs::{Client, Reliability};
use tokio::net::UdpSocket;

use super::*;

/// Less than any limit for a single connection
const MESSAGE: usize = 480_000;

/// Ends them when it is dropped
pub struct Holders {
    tasks: Vec<tokio::task::JoinHandle<()>>,
    /// How many times one of them had to leave
    pub ended: Arc<std::sync::atomic::AtomicUsize>,
}

impl Holders {
    pub async fn start(count: usize, server: SocketAddr) -> Result<Self> {
        let ended = Arc::<std::sync::atomic::AtomicUsize>::default();
        let mut tasks = Vec::new();
        for _ in 0..count {
            let (address, path) = without_the_last_part(server).await?;
            let ended = ended.clone();
            tasks.push(path);
            tasks.push(tokio::spawn(async move {
                loop {
                    let Ok(connection) = Client::default().connect(address).await else {
                        sleep(Duration::from_millis(100)).await;
                        continue;
                    };
                    let _ = connection.send(vec![7; MESSAGE].into(), Reliability::ReliableOrdered);
                    connection.wait_closed().await;
                    ended.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }));
        }
        Ok(Self { tasks, ended })
    }
}

impl Drop for Holders {
    fn drop(&mut self) {
        self.tasks.iter().for_each(tokio::task::JoinHandle::abort);
    }
}

/// An address that leads to the server for a single client, but without datagrams that have the last part of a message
async fn without_the_last_part(server: SocketAddr) -> Result<(SocketAddr, tokio::task::JoinHandle<()>)> {
    let here = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let there = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    there.connect(server).await?;
    let address = here.local_addr()?;
    let path = tokio::spawn(async move {
        let (mut up, mut down) = (vec![0; 65_536], vec![0; 65_536]);
        let mut client = None;
        loop {
            tokio::select! {
                Ok((size, from)) = here.recv_from(&mut up) => {
                    client = Some(from);
                    if !has_last_part(&up[..size]) {
                        let _ = there.send(&up[..size]).await;
                    }
                }
                Ok(size) = there.recv(&mut down) => {
                    if let Some(client) = client {
                        let _ = here.send_to(&down[..size], client).await;
                    }
                }
                else => {}
            }
        }
    });
    Ok((address, path))
}

/// Whether a datagram has the last part of a message that is split
fn has_last_part(datagram: &[u8]) -> bool {
    // With frames in it, not an acknowledgement or a message without a connection
    if datagram.len() < 4 || datagram[0] & 0b1110_0000 != 0b1000_0000 {
        return false;
    }
    let mut rest = &datagram[4..];
    while let [flags, high, low, after @ ..] = rest {
        let size = usize::from(u16::from_be_bytes([*high, *low])).div_ceil(8);
        let reliability = flags >> 5;
        let reliable = if matches!(reliability, 2 | 3 | 4 | 6 | 7) { 3 } else { 0 };
        let ordered = match reliability {
            1 | 4 => 7,
            3 | 7 => 4,
            _ => 0,
        };
        let is_split = flags & 0b1_0000 != 0;
        let header = reliable + ordered + if is_split { 10 } else { 0 };
        let Some((header, after)) = after.split_at_checked(header) else { return false };
        if is_split {
            let part = &header[reliable + ordered..];
            let count = u32::from_be_bytes([part[0], part[1], part[2], part[3]]);
            let index = u32::from_be_bytes([part[6], part[7], part[8], part[9]]);
            if index + 1 == count {
                return true;
            }
        }
        rest = after.get(size..).unwrap_or_default();
    }
    false
}
