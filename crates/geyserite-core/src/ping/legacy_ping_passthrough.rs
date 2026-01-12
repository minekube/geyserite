//! Legacy ping passthrough thread for periodically pinging the Java server
//!
//! Ported from: org/geysermc/geyser/ping/GeyserLegacyPingPassthrough.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/ping/GeyserLegacyPingPassthrough.java

use super::{IGeyserPingPassthrough, PingInfo};
use crate::geyser::Geyser;
use geyserite_protocol_java::minecraft_codec::PROTOCOL_VERSION as JAVA_PROTOCOL_VERSION;
use parking_lot::RwLock;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::task;
use tracing::{debug, error};

/// HAProxy binary protocol prefix
const HAPROXY_BINARY_PREFIX: &[u8] = &[13, 10, 13, 10, 0, 13, 10, 81, 85, 73, 84, 10];

/// Legacy ping passthrough implementation
///
/// Runs a background thread that periodically pings the Java server
/// to retrieve MOTD and player count information.
pub struct GeyserLegacyPingPassthrough {
    /// Cached ping information
    ping_info: Arc<RwLock<Option<PingInfo>>>,
    /// Shutdown flag
    shutdown: Arc<AtomicBool>,
}

impl GeyserLegacyPingPassthrough {
    /// Initialize and start the ping passthrough thread
    ///
    /// Returns None if passthrough is disabled in config
    pub fn init(geyser: Arc<Geyser>) -> Option<Arc<Self>> {
        let config = geyser.config();

        if !config.motd.passthrough_motd && !config.motd.passthrough_player_counts {
            return None;
        }

        // Ensure delay is not zero
        let interval = if config.motd.ping_passthrough_interval == 0 {
            1
        } else {
            config.motd.ping_passthrough_interval
        };

        debug!(
            "Scheduling ping passthrough at an interval of {} second(s)",
            interval
        );

        let passthrough = Arc::new(Self {
            ping_info: Arc::new(RwLock::new(None)),
            shutdown: Arc::new(AtomicBool::new(false)),
        });

        // Spawn background task
        let passthrough_clone = passthrough.clone();
        task::spawn(async move {
            passthrough_clone.run(geyser, interval).await;
        });

        Some(passthrough)
    }

    /// Background ping loop
    async fn run(&self, geyser: Arc<Geyser>, interval_seconds: u32) {
        let interval = Duration::from_secs(interval_seconds as u64);

        while !self.shutdown.load(Ordering::SeqCst) {
            // Run the blocking ping operation in a blocking task
            let ping_result = {
                let geyser_clone = geyser.clone();
                task::spawn_blocking(move || Self::ping_server(&geyser_clone)).await
            };

            match ping_result {
                Ok(Ok(info)) => {
                    *self.ping_info.write() = Some(info);
                }
                Ok(Err(e)) => {
                    debug!("Ping passthrough error: {}", e);
                    *self.ping_info.write() = None;
                }
                Err(e) => {
                    error!("Ping passthrough task panicked: {}", e);
                    *self.ping_info.write() = None;
                }
            }

            tokio::time::sleep(interval).await;
        }
    }

    /// Ping the Java server and retrieve server list information
    fn ping_server(geyser: &Geyser) -> anyhow::Result<PingInfo> {
        let config = geyser.config();
        let address = &config.remote.address;
        let port = config.remote.port;

        // Connect with 5 second timeout
        let socket_addr = format!("{}:{}", address, port);
        let mut stream = TcpStream::connect_timeout(
            &socket_addr.parse::<SocketAddr>()?,
            Duration::from_secs(5),
        )?;

        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;

        // Build handshake packet (packet ID 0x00)
        let mut handshake = Vec::new();
        handshake.push(0x00); // Packet ID

        // Protocol version (VarInt)
        write_var_int(&mut handshake, JAVA_PROTOCOL_VERSION)?;

        // Server address (VarInt length + UTF-8 bytes)
        write_var_int(&mut handshake, address.len() as i32)?;
        handshake.extend_from_slice(address.as_bytes());

        // Server port (unsigned short, big-endian)
        handshake.extend_from_slice(&port.to_be_bytes());

        // Next state: 1 (status)
        write_var_int(&mut handshake, 1)?;

        // Write handshake packet
        if config.advanced.java.use_haproxy_protocol {
            // Write HAProxy protocol header
            stream.write_all(HAPROXY_BINARY_PREFIX)?;

            // HAProxy command and protocol
            let local_addr = stream.local_addr()?;
            let remote_addr = stream.peer_addr()?;

            let is_ipv4 = local_addr.is_ipv4();

            stream.write_all(&[
                (0x02 << 4) | 0x01, // Version 2, PROXY command
                if is_ipv4 { 0x11 } else { 0x21 }, // TCP4 or TCP6
            ])?;

            // Address length
            let addr_len: u16 = if is_ipv4 {
                4 + 4 + 2 + 2 // src + dst + src port + dst port
            } else {
                16 + 16 + 2 + 2
            };
            stream.write_all(&addr_len.to_be_bytes())?;

            // Write addresses
            match (local_addr, remote_addr) {
                (SocketAddr::V4(local), SocketAddr::V4(remote)) => {
                    stream.write_all(&local.ip().octets())?;
                    stream.write_all(&remote.ip().octets())?;
                    stream.write_all(&local.port().to_be_bytes())?;
                    stream.write_all(&remote.port().to_be_bytes())?;
                }
                (SocketAddr::V6(local), SocketAddr::V6(remote)) => {
                    stream.write_all(&local.ip().octets())?;
                    stream.write_all(&remote.ip().octets())?;
                    stream.write_all(&local.port().to_be_bytes())?;
                    stream.write_all(&remote.port().to_be_bytes())?;
                }
                _ => {
                    return Err(anyhow::anyhow!("Address family mismatch"));
                }
            }
        }

        // Write packet length + packet data
        write_var_int(&mut stream, handshake.len() as i32)?;
        stream.write_all(&handshake)?;

        // Write status request packet (packet ID 0x00, no data)
        write_var_int(&mut stream, 1)?; // Packet length
        stream.write_all(&[0x00])?; // Packet ID

        // Read response
        let _packet_length = read_var_int(&mut stream)?;
        let packet_id = read_var_int(&mut stream)?;

        if packet_id != 0x00 {
            return Err(anyhow::anyhow!(
                "Unexpected packet ID: expected 0x00, got 0x{:02x}",
                packet_id
            ));
        }

        // Read JSON response
        let json_length = read_var_int(&mut stream)? as usize;
        let mut json_buffer = vec![0u8; json_length];
        stream.read_exact(&mut json_buffer)?;

        // Send ping packet (packet ID 0x01 + timestamp)
        write_var_int(&mut stream, 9)?; // Packet length (1 + 8)
        stream.write_all(&[0x01])?; // Packet ID
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        stream.write_all(&timestamp.to_be_bytes())?;

        // Read pong response (ignore)
        let _pong_length = read_var_int(&mut stream)?;

        // Parse JSON
        let ping_info: PingInfo = serde_json::from_slice(&json_buffer).map_err(|e| {
            error!("Failed to parse JSON: {}", e);
            error!("JSON: {}", String::from_utf8_lossy(&json_buffer));
            e
        })?;

        Ok(ping_info)
    }

    /// Shutdown the ping passthrough thread
    pub fn shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
    }
}

impl IGeyserPingPassthrough for GeyserLegacyPingPassthrough {
    fn get_ping_information(&self, _address: &SocketAddr) -> Option<PingInfo> {
        self.ping_info.read().clone()
    }
}

/// Write a VarInt to a buffer
fn write_var_int(buffer: &mut impl Write, mut value: i32) -> std::io::Result<()> {
    loop {
        let mut temp = (value & 0x7F) as u8;
        value = ((value as u32) >> 7) as i32;
        if value != 0 {
            temp |= 0x80;
        }
        buffer.write_all(&[temp])?;
        if value == 0 {
            break;
        }
    }
    Ok(())
}

/// Read a VarInt from a stream
fn read_var_int(stream: &mut impl Read) -> std::io::Result<i32> {
    let mut num_read = 0;
    let mut result = 0i32;
    let mut read = [0u8; 1];

    loop {
        stream.read_exact(&mut read)?;
        let value = read[0];
        result |= ((value & 0x7F) as i32) << (7 * num_read);

        num_read += 1;
        if num_read > 5 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "VarInt is too big",
            ));
        }

        if (value & 0x80) == 0 {
            break;
        }
    }

    Ok(result)
}
