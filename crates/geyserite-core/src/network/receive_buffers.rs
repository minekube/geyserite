//! How much the kernel may keep for us of what others send, if the memory is limited
//!
//! That counts for the limit of a container, and it fills up as soon as we don't get to read for a moment. What
//! doesn't fit waits at the server, and a client sends it again. Java leaves all of this to the kernel, and so does
//! everybody here without such a limit.

use std::io;
use std::net::SocketAddr;
#[cfg(target_os = "linux")]
use std::time::Duration;
use std::time::Instant;

use tokio::net::{TcpSocket, TcpStream};

/// With more memory than this the buffers of 100 players don't matter
const SMALL_MEMORY: u64 = 512 * 1024 * 1024;

/// For a server when a player joins, and later while it sends much. Without it the kernel takes up to 6 MiB for a
/// connection that is read fast. Linux takes twice of what it is told, so this is 256 KiB there, or about 5 MB a
/// second if there and back takes 50 ms.
const LARGE: u32 = 128 * 1024;
/// While a player just walks around
#[cfg(target_os = "linux")]
const SMALL: u32 = 16 * 1024;
/// So much on its way at once nearly fills the small one
#[cfg(target_os = "linux")]
const MUCH: u128 = 12 * 1024;
/// How long that must not happen before the buffer gets small
#[cfg(target_os = "linux")]
const QUIET_TIME: Duration = Duration::from_secs(2);
/// Chunks come 20 times a second, so what comes in less time tells nothing
#[cfg(target_os = "linux")]
const SHORTEST_TIME: Duration = Duration::from_millis(50);
/// The largest segment a server may send. On the same machine it would be 64 KiB, and one that doesn't fit into the
/// buffer as a whole is only sent after waiting in vain. Others have less than this anyway.
#[cfg(target_os = "linux")]
const SEGMENT: u32 = 4096;

/// For all clients together, which share one socket. That is more than most systems have by default, as in Java.
const CLIENTS: usize = 512 * 1024;

fn is_limited(memory_limit: Option<u64>) -> bool {
    memory_limit.is_some_and(|limit| limit <= SMALL_MEMORY)
}

/// The size for a socket that all clients share, `None` for as much as they like
pub(super) fn for_clients() -> Option<usize> {
    is_limited(crate::memory::limit()).then_some(CLIENTS)
}

/// Connects to a server
pub(super) async fn connect(
    address: SocketAddr,
    memory_limit: Option<u64>,
) -> io::Result<(TcpStream, Option<ServerBuffer>)> {
    if !is_limited(memory_limit) {
        return Ok((TcpStream::connect(address).await?, None));
    }
    let socket = if address.is_ipv4() { TcpSocket::new_v4()? } else { TcpSocket::new_v6()? };
    // Both have to be known before the connection is made, as the sides agree on the scale of the window then
    socket.set_recv_buffer_size(LARGE)?;
    #[cfg(target_os = "linux")]
    let adjusts = socket2::SockRef::from(&socket).set_tcp_mss(SEGMENT).is_ok();
    let stream = socket.connect(address).await?;
    #[cfg(target_os = "linux")]
    return Ok((stream, adjusts.then(|| ServerBuffer::new(Instant::now()))));
    #[cfg(not(target_os = "linux"))]
    Ok((stream, None))
}

/// The buffer for one server, which is only large while it is needed. Others than Linux don't say how an open
/// connection takes that, so there it stays as it is.
#[cfg(not(target_os = "linux"))]
pub(super) enum ServerBuffer {}

#[cfg(not(target_os = "linux"))]
impl ServerBuffer {
    pub(super) fn received(&mut self, _bytes: usize, _now: Instant, _stream: &TcpStream) {
        match *self {}
    }
}

#[cfg(target_os = "linux")]
pub(super) struct ServerBuffer {
    is_large: bool,
    /// There and back, once something came
    round_trip: Option<Duration>,
    /// What came since when
    received: usize,
    since: Instant,
    /// When it was much, the last time
    much: Instant,
}

#[cfg(target_os = "linux")]
impl ServerBuffer {
    fn new(now: Instant) -> Self {
        Self { is_large: true, round_trip: None, received: 0, since: now, much: now }
    }

    /// So many bytes were read
    pub(super) fn received(&mut self, bytes: usize, now: Instant, stream: &TcpStream) {
        let round_trip = *self.round_trip.get_or_insert_with(|| round_trip(stream));
        if self.is_much(bytes, now, round_trip) {
            self.much = now;
        }
        let is_large = now.saturating_duration_since(self.much) < QUIET_TIME;
        if is_large != self.is_large {
            self.is_large = is_large;
            // The kernel keeps what is there already, even if that is more
            let size = if is_large { LARGE } else { SMALL };
            if let Err(error) = socket2::SockRef::from(stream).set_recv_buffer_size(size as usize) {
                tracing::debug!("Could not change the buffer of a Java server: {error}");
            }
        }
    }

    /// Whether the server needs the large one to send that fast. The further away it is, the more is on its way.
    fn is_much(&mut self, bytes: usize, now: Instant, round_trip: Duration) -> bool {
        let time = round_trip.max(SHORTEST_TIME);
        if now.saturating_duration_since(self.since) > time {
            self.since = now;
            self.received = 0;
        }
        self.received += bytes;
        self.received as u128 * round_trip.as_micros() >= MUCH * time.as_micros()
    }
}

/// How long there and back takes at least
#[cfg(target_os = "linux")]
fn round_trip(stream: &TcpStream) -> Duration {
    use std::os::fd::AsRawFd;

    // SAFETY: it only has numbers
    let mut info: libc::tcp_info = unsafe { std::mem::zeroed() };
    let mut size = std::mem::size_of_val(&info) as libc::socklen_t;
    // SAFETY: the socket is open, and the kernel writes at most `size` bytes
    let result = unsafe {
        libc::getsockopt(stream.as_raw_fd(), libc::IPPROTO_TCP, libc::TCP_INFO, (&raw mut info).cast(), &mut size)
    };
    match (result, info.tcpi_min_rtt) {
        (0, 0) => Duration::from_micros(info.tcpi_rtt.into()),
        (0, least) => Duration::from_micros(least.into()),
        // As if it was far away, so that the buffer stays large while something comes
        _ => Duration::from_secs(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    #[tokio::test]
    async fn without_a_small_limit_it_is_up_to_the_kernel() {
        assert!(!is_limited(None));
        assert!(!is_limited(Some(2048 * MIB)));
        assert!(is_limited(Some(64 * MIB)));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        assert!(connect(listener.local_addr().unwrap(), None).await.unwrap().1.is_none());
    }

    #[cfg(target_os = "linux")]
    mod linux {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        use super::*;

        const NEAR: Duration = Duration::from_micros(50);
        const FAR: Duration = Duration::from_millis(100);

        fn unread(stream: &TcpStream) -> usize {
            use std::os::fd::AsRawFd;
            let mut unread: libc::c_int = 0;
            // SAFETY: the socket is open, and this only writes the number
            assert_eq!(unsafe { libc::ioctl(stream.as_raw_fd(), libc::FIONREAD, &mut unread) }, 0);
            unread as usize
        }

        /// A connection of a proxy with little memory
        async fn connected(host: &str) -> (TcpStream, ServerBuffer, TcpStream) {
            let listener = TcpListener::bind(host).await.unwrap();
            let (stream, buffer) = connect(listener.local_addr().unwrap(), Some(64 * MIB)).await.unwrap();
            (stream, buffer.unwrap(), listener.accept().await.unwrap().0)
        }

        /// How much the kernel takes from a server that always has more
        async fn kept(stream: &TcpStream, server: TcpStream) -> (usize, TcpStream) {
            let server = server.into_std().unwrap();
            let mut sender = TcpStream::from_std(server.try_clone().unwrap()).unwrap();
            let sending = tokio::spawn(async move { while sender.write_all(&[7; 64 * 1024]).await.is_ok() {} });
            tokio::time::sleep(Duration::from_millis(500)).await;
            sending.abort();
            let _ = sending.await;
            (unread(stream), TcpStream::from_std(server).unwrap())
        }

        #[tokio::test]
        async fn the_kernel_keeps_little_of_a_server_that_was_quiet() {
            for host in ["127.0.0.1:0", "[::1]:0"] {
                let (mut stream, mut buffer, mut server) = connected(host).await;
                // The kernel would take more and more while it is read fast
                let sending = tokio::spawn(async move {
                    for _ in 0..1600 {
                        server.write_all(&[7; 64 * 1024]).await.unwrap();
                    }
                    server
                });
                let mut bytes = vec![0; 1024 * 1024];
                let mut left = 1600 * 64 * 1024;
                while left > 0 {
                    left -= stream.read(&mut bytes).await.unwrap();
                }
                let (large, _) = kept(&stream, sending.await.unwrap()).await;
                assert!((64 * 1024..=256 * 1024).contains(&large), "{large} bytes");

                // What waits already stays there
                buffer.received(1, Instant::now() + QUIET_TIME, &stream);
                assert!(!buffer.is_large);
                assert_eq!(unread(&stream), large);
            }
        }

        #[tokio::test]
        async fn a_small_buffer_gets_large_again() {
            let (mut stream, mut buffer, mut server) = connected("127.0.0.1:0").await;
            buffer.received(1, Instant::now() + QUIET_TIME, &stream);
            // The server may still send what it was allowed to before
            let mut bytes = vec![0; 3000];
            for _ in 0..200 {
                server.write_all(&bytes).await.unwrap();
                stream.read_exact(&mut bytes).await.unwrap();
            }
            let (small, _server) = kept(&stream, server).await;
            assert!((8 * 1024..=40 * 1024).contains(&small), "{small} bytes");

            buffer.round_trip = Some(FAR);
            buffer.received(small, Instant::now() + QUIET_TIME, &stream);
            assert!(buffer.is_large);
            assert_eq!(socket2::SockRef::from(&stream).recv_buffer_size().unwrap(), 2 * LARGE as usize);
        }

        #[test]
        fn it_is_much_if_the_small_buffer_would_be_full() {
            let start = Instant::now();
            let much = |round_trip, bytes: &[usize], pause: u64| {
                let mut buffer = ServerBuffer::new(start);
                bytes.iter().zip(0..).any(|(bytes, index)| {
                    buffer.is_much(*bytes, start + Duration::from_millis(index * pause), round_trip)
                })
            };
            // A row of chunks as Paper sends it
            assert!(!much(NEAR, &[10_000; 20], 50));
            assert!(much(FAR, &[10_000; 20], 50));
            // Next to us nothing is on its way for long
            assert!(!much(NEAR, &[1_000_000; 5], 50));
            assert!(much(Duration::from_millis(20), &[20_000; 5], 20));
            // Entities that move
            assert!(!much(FAR, &[500; 100], 50));
            assert!(much(FAR, &[14_000], 0));
        }

        #[tokio::test]
        async fn the_distance_of_a_server_is_known() {
            let (stream, ..) = connected("127.0.0.1:0").await;
            assert!((Duration::from_nanos(1)..Duration::from_millis(50)).contains(&round_trip(&stream)));
        }
    }
}
