//! Asks the Java server for its MOTD and player count now and then.
//!
//! Ported from: org/geysermc/geyser/ping/GeyserLegacyPingPassthrough.java
//! Ported from: org/geysermc/geyser/ping/IGeyserPingPassthrough.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/ping/GeyserLegacyPingPassthrough.java

use std::future::Future;
use std::io::{self, ErrorKind};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use geyserite_protocol_java::minecraft_codec::PROTOCOL_VERSION as JAVA_PROTOCOL_VERSION;
use parking_lot::RwLock;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;
use tracing::{debug, error, warn};

use super::GeyserPingInfo;
use crate::config::GeyserConfig;
use crate::util::web_utils::resolve_address;

const HAPROXY_BINARY_PREFIX: [u8; 12] = [13, 10, 13, 10, 0, 13, 10, 81, 85, 73, 84, 10];
const TIMEOUT: Duration = Duration::from_secs(5);
/// The largest packet of the Java protocol.
const MAX_ANSWER: usize = 2_097_151;

/// Pings until it is dropped.
pub struct GeyserLegacyPingPassthrough {
    ping_info: Arc<RwLock<Option<GeyserPingInfo>>>,
    task: JoinHandle<()>,
}

enum PingError {
    UnknownHost,
    Json(serde_json::Error),
    Io(io::Error),
}

impl From<io::Error> for PingError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl GeyserLegacyPingPassthrough {
    /// Starts pinging, unless the config passes nothing through.
    pub fn init(config: Arc<GeyserConfig>) -> Option<Self> {
        if !config.motd.passthrough_motd && !config.motd.passthrough_player_counts {
            return None;
        }
        // Ensure delay is not zero
        let interval = match config.motd.ping_passthrough_interval {
            0 => 1,
            interval => interval,
        };
        debug!("Scheduling ping passthrough at an interval of {interval} second(s).");
        let ping_info = Arc::new(RwLock::new(None));
        let latest = ping_info.clone();
        let task = tokio::spawn(async move {
            loop {
                update(&latest, ping(&config).await);
                // Java can't sleep for a negative time either, so the first answer stays
                let Ok(interval) = interval.try_into() else { break };
                tokio::time::sleep(Duration::from_secs(interval)).await;
            }
        });
        Some(Self { ping_info, task })
    }

    pub fn ping_information(&self) -> Option<GeyserPingInfo> {
        self.ping_info.read().clone()
    }
}

impl Drop for GeyserLegacyPingPassthrough {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn update(latest: &RwLock<Option<GeyserPingInfo>>, answer: Result<GeyserPingInfo, PingError>) {
    match answer {
        Ok(info) => *latest.write() = Some(info),
        // These keep the last known value
        Err(PingError::UnknownHost) => {
            warn!("Unable to resolve remote host! Is the remote server down or invalid?");
        }
        Err(PingError::Json(error)) => error!("Failed to parse json when pinging server! {error}"),
        Err(PingError::Io(error)) => match error.kind() {
            ErrorKind::TimedOut | ErrorKind::ConnectionRefused => {
                *latest.write() = None;
                debug!("Connection timeout for ping passthrough.");
            }
            ErrorKind::UnexpectedEof => {
                *latest.write() = None;
                warn!("Failed to ping the remote Java server! Is it online and configured in Geyser's config?");
            }
            _ => error!("IO error while trying to use legacy ping passthrough: {error}"),
        },
    }
}

async fn ping(config: &GeyserConfig) -> Result<GeyserPingInfo, PingError> {
    let (host, port) = (config.remote.address.as_str(), config.remote.port);
    let address = resolve_address(host, port).await.map_err(|_| PingError::UnknownHost)?;
    let mut stream = in_time(TcpStream::connect(address)).await?;

    let mut handshake = vec![0];
    write_var_int(&mut handshake, JAVA_PROTOCOL_VERSION as u32);
    write_var_int(&mut handshake, host.len() as u32);
    handshake.extend(host.as_bytes());
    handshake.extend(port.to_be_bytes());
    handshake.push(1);

    let mut request = Vec::new();
    if config.advanced.java.use_haproxy_protocol {
        request = haproxy_header(stream.local_addr()?, address);
    }
    write_var_int(&mut request, handshake.len() as u32);
    request.extend(handshake);
    request.extend([1, 0]);
    in_time(stream.write_all(&request)).await?;

    let answer = in_time(read_answer(&mut stream)).await?;

    let mut request = vec![9, 1];
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    request.extend((now.as_millis() as i64).to_be_bytes());
    in_time(stream.write_all(&request)).await?;
    in_time(read_var_int(&mut stream)).await?;

    serde_json::from_slice(&answer).map_err(PingError::Json)
}

async fn in_time<T>(work: impl Future<Output = io::Result<T>>) -> io::Result<T> {
    tokio::time::timeout(TIMEOUT, work).await.unwrap_or_else(|_| Err(ErrorKind::TimedOut.into()))
}

/// Based on Netty's HAProxyMessageEncoder.
fn haproxy_header(source: SocketAddr, destination: SocketAddr) -> Vec<u8> {
    let mut header = HAPROXY_BINARY_PREFIX.to_vec();
    // Version 2, and the PROXY command
    header.push(0x02 << 4 | 0x01);
    // TCP over IPv4 or over IPv6
    header.push(if source.is_ipv4() { 0x11 } else { 0x21 });
    let mut addresses = Vec::new();
    for address in [source, destination] {
        match address {
            SocketAddr::V4(address) => addresses.extend(address.ip().octets()),
            SocketAddr::V6(address) => addresses.extend(address.ip().octets()),
        }
    }
    addresses.extend(source.port().to_be_bytes());
    addresses.extend(destination.port().to_be_bytes());
    header.extend((addresses.len() as u16).to_be_bytes());
    header.extend(addresses);
    header
}

/// Reads the JSON in the status response.
async fn read_answer(stream: &mut (impl AsyncRead + Unpin)) -> io::Result<Vec<u8>> {
    read_var_int(stream).await?;
    read_var_int(stream).await?;
    let length = read_var_int(stream).await? as usize;
    if length > MAX_ANSWER {
        return Err(io::Error::new(ErrorKind::InvalidData, "The status is too long"));
    }
    let mut json = vec![0; length];
    stream.read_exact(&mut json).await?;
    Ok(json)
}

fn write_var_int(buffer: &mut Vec<u8>, mut value: u32) {
    while value > 0x7f {
        buffer.push(value as u8 | 0x80);
        value >>= 7;
    }
    buffer.push(value as u8);
}

async fn read_var_int(stream: &mut (impl AsyncRead + Unpin)) -> io::Result<u32> {
    let mut value = 0;
    for position in 0..5 {
        let byte = stream.read_u8().await?;
        value |= u32::from(byte & 0x7f) << (7 * position);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(io::Error::new(ErrorKind::InvalidData, "The number is too long"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ping::Players;
    use tokio::net::TcpListener;

    fn config(port: u16) -> GeyserConfig {
        let mut config = GeyserConfig::default();
        config.remote.address = "localhost".to_owned();
        config.remote.port = port;
        config
    }

    /// Answers one client with a status, and returns what it sent.
    async fn answer_with(listener: TcpListener, json: &str, request_length: usize) -> Vec<u8> {
        let (mut client, _) = listener.accept().await.unwrap();
        let mut request = vec![0; request_length];
        client.read_exact(&mut request).await.unwrap();
        let mut packet = vec![0];
        write_var_int(&mut packet, json.len() as u32);
        packet.extend(json.as_bytes());
        let mut answer = Vec::new();
        write_var_int(&mut answer, packet.len() as u32);
        answer.extend(packet);
        client.write_all(&answer).await.unwrap();
        let mut ping = [0; 10];
        client.read_exact(&mut ping).await.unwrap();
        assert_eq!(ping[..2], [9, 1]);
        client.write_all(&ping).await.unwrap();
        request
    }

    #[tokio::test]
    async fn asks_the_java_server() {
        // The name has an IPv6 address too, on most computers
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut expected = vec![0];
        write_var_int(&mut expected, JAVA_PROTOCOL_VERSION as u32);
        expected.push(9);
        expected.extend(b"localhost");
        expected.extend(port.to_be_bytes());
        expected.push(1);
        expected.insert(0, expected.len() as u8);
        expected.extend([1, 0]);

        let long = "x".repeat(200);
        let json = format!(r#"{{"description":{{"text":"{long}"}},"players":{{"max":20,"online":3}}}}"#);
        let config = config(port);
        let both = async { tokio::join!(ping(&config), answer_with(listener, &json, expected.len())) };
        let (info, request) =
            tokio::time::timeout(Duration::from_secs(10), both).await.expect("it asked somewhere else");
        assert_eq!(request, expected);
        let info = info.ok().expect("an answer");
        assert_eq!(info.description, Some(format!(r#"{{"text":"{long}"}}"#)));
        assert_eq!(info.players, Some(Players { max: 20, online: 3 }));
    }

    #[test]
    fn introduces_itself_to_a_proxy() {
        let header = haproxy_header("10.0.0.1:4660".parse().unwrap(), "10.0.0.2:25565".parse().unwrap());
        assert_eq!(header[..12], *b"\r\n\r\n\0\r\nQUIT\n");
        assert_eq!(header[12..], [0x21, 0x11, 0, 12, 10, 0, 0, 1, 10, 0, 0, 2, 0x12, 0x34, 99, 221]);
    }

    #[tokio::test]
    async fn forgets_the_answer_of_a_server_that_is_gone_but_not_of_one_it_cannot_resolve() {
        let known = GeyserPingInfo { description: Some("{}".to_owned()), players: None };
        let latest = RwLock::new(Some(known.clone()));
        update(&latest, Err(PingError::UnknownHost));
        update(&latest, serde_json::from_str("no").map_err(PingError::Json));
        assert_eq!(*latest.read(), Some(known));

        // The port is free again once the listener is dropped
        let port = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
        update(&latest, ping(&config(port)).await);
        assert_eq!(*latest.read(), None);
    }

    #[tokio::test]
    async fn does_nothing_unless_the_config_passes_something_through() {
        let mut config = config(1);
        config.motd.passthrough_motd = false;
        config.motd.passthrough_player_counts = false;
        assert!(GeyserLegacyPingPassthrough::init(Arc::new(config.clone())).is_none());
        config.motd.passthrough_motd = true;
        assert!(GeyserLegacyPingPassthrough::init(Arc::new(config)).is_some());
    }

    #[tokio::test]
    async fn asks_only_once_with_a_negative_interval() {
        let mut config = config(1);
        config.motd.ping_passthrough_interval = -1;
        let mut passthrough = GeyserLegacyPingPassthrough::init(Arc::new(config)).unwrap();
        tokio::time::timeout(Duration::from_secs(10), &mut passthrough.task).await.unwrap().unwrap();
    }
}
