//! Sits between the proxy and the server and writes down when something passes
//!
//! Packets below the size from which they are compressed can be read as they are. That is enough for the steps of a
//! player and for the keep-alive packets, which the proxy answers itself.

use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};

#[derive(Default)]
pub struct Seen {
    /// When the proxy sent a step, with the x and z of the player
    pub steps: Vec<(Instant, f64, f64)>,
    /// How long the proxy took to answer the server
    pub answers: Vec<(Instant, Duration)>,
}

pub type Tap = Arc<Mutex<Seen>>;

pub async fn listen(address: SocketAddr, server: SocketAddr) -> io::Result<Tap> {
    let listener = TcpListener::bind(address).await?;
    let tap = Tap::default();
    let seen = tap.clone();
    tokio::spawn(async move {
        while let Ok((proxy, _)) = listener.accept().await {
            tokio::spawn(connect(proxy, server, seen.clone()));
        }
    });
    Ok(tap)
}

async fn connect(proxy: TcpStream, server: SocketAddr, seen: Tap) -> io::Result<()> {
    let server = TcpStream::connect(server).await?;
    proxy.set_nodelay(true)?;
    server.set_nodelay(true)?;
    let (from_proxy, to_proxy) = proxy.into_split();
    let (from_server, to_server) = server.into_split();
    let asked = Arc::new(Mutex::new(HashMap::new()));
    let waiting = asked.clone();
    let questions = pass_on(from_server, to_proxy, move |body, now| {
        if let Some(id) = keep_alive(body) {
            waiting.lock().unwrap().insert(id, now);
        }
    });
    let answers = pass_on(from_proxy, to_server, move |body, now| {
        if let Some(start) = keep_alive(body).and_then(|id| asked.lock().unwrap().remove(&id)) {
            seen.lock().unwrap().answers.push((now, now - start));
        } else if let Some((x, z)) = step(body) {
            seen.lock().unwrap().steps.push((now, x, z));
        }
    });
    tokio::select! {
        result = questions => result,
        result = answers => result,
    }
}

/// An id of one byte and a number of the server, which comes back as it is
fn keep_alive(body: &[u8]) -> Option<[u8; 8]> {
    body.get(1..)?.try_into().ok()
}

/// An id of one byte and the position, in packets with and without a rotation. The swarm stays at one height.
fn step(body: &[u8]) -> Option<(f64, f64)> {
    let number = |index: usize| Some(f64::from_be_bytes(body.get(1 + index * 8..)?.get(..8)?.try_into().ok()?));
    let is_step = matches!(body.len(), 26 | 34) && (number(1)? - f64::from(super::HEIGHT)).abs() < 1.0;
    is_step.then_some((number(0)?, number(2)?))
}

/// Gives the packets that aren't compressed to `see`
async fn pass_on(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    mut see: impl FnMut(&[u8], Instant),
) -> io::Result<()> {
    let mut buffer = vec![0; 64 * 1024];
    let mut rest = Vec::new();
    loop {
        let read = from.read(&mut buffer).await?;
        if read == 0 {
            return to.shutdown().await;
        }
        let now = Instant::now();
        rest.extend_from_slice(&buffer[..read]);
        let mut start = 0;
        while let Some((length, size)) = varint(&rest[start..]) {
            let Some(frame) = rest[start + size..].get(..length) else { break };
            // Without a size, so that it isn't compressed
            if let Some(body) = frame.strip_prefix(&[0]) {
                see(body, now);
            }
            start += size + length;
        }
        rest.drain(..start);
        to.write_all(&buffer[..read]).await?;
    }
}

/// The number and how many bytes it has
fn varint(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut number = 0;
    for (index, byte) in bytes.iter().enumerate().take(5) {
        number |= usize::from(byte & 0x7F) << (7 * index);
        if byte & 0x80 == 0 {
            return Some((number, index + 1));
        }
    }
    None
}
