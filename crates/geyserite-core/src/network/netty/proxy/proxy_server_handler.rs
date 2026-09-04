//! Proxy server handler for HAProxy protocol
//!
//! Ported from: org/geysermc/geyser/network/netty/proxy/ProxyServerHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/netty/proxy/ProxyServerHandler.java
//!
//! Handles incoming proxy protocol messages to determine client's real IP address.
//! Supports both PROXY protocol v1 (text) and v2 (binary).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::fmt::Display;

/// PROXY protocol v2 signature (12 bytes)
const PROXY_V2_SIGNATURE: &[u8; 12] = b"\x0D\x0A\x0D\x0A\x00\x0D\x0A\x51\x55\x49\x54\x0A";

/// PROXY protocol v1 header prefix
const PROXY_V1_PREFIX: &[u8; 5] = b"PROXY";

/// Handler for HAProxy PROXY protocol
pub struct ProxyServerHandler {
    proxy_address: Option<SocketAddr>,
}

impl ProxyServerHandler {
    pub fn new() -> Self {
        Self {
            proxy_address: None,
        }
    }

    /// Processes a proxy protocol message to extract the real client address
    ///
    /// Returns the number of bytes consumed from the message, or 0 if the
    /// message is not a valid PROXY protocol header.
    pub fn channel_read(&mut self, msg: &[u8]) -> usize {
        // Try v2 first (binary)
        if msg.len() >= 16 && msg.starts_with(PROXY_V2_SIGNATURE) {
            return self.parse_proxy_v2(msg);
        }

        // Try v1 (text)
        if msg.len() >= 8 && msg.starts_with(PROXY_V1_PREFIX) {
            return self.parse_proxy_v1(msg);
        }

        0
    }

    /// Parse PROXY protocol v1 (text format)
    ///
    /// Format: "PROXY <INET_PROTOCOL> <SRC_IP> <DST_IP> <SRC_PORT> <DST_PORT>\r\n"
    fn parse_proxy_v1(&mut self, msg: &[u8]) -> usize {
        // Find the end of the header (CRLF)
        let Some(crlf_pos) = msg.windows(2).position(|w| w == b"\r\n") else {
            tracing::warn!("PROXY v1: No CRLF found");
            return 0;
        };

        let header_len = crlf_pos + 2;
        let header = match std::str::from_utf8(&msg[..crlf_pos]) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("PROXY v1: Invalid UTF-8: {}", e);
                return 0;
            }
        };

        // Split by spaces
        let parts: Vec<&str> = header.split(' ').collect();

        // Expected: PROXY TCP4 src_ip dst_ip src_port dst_port
        if parts.len() < 6 {
            // Could be "PROXY UNKNOWN" which means no info available
            if parts.len() >= 2 && parts[1] == "UNKNOWN" {
                tracing::debug!("PROXY v1: UNKNOWN (no client info)");
                return header_len;
            }
            tracing::warn!("PROXY v1: Invalid format, expected 6 parts got {}", parts.len());
            return 0;
        }

        // Parse based on protocol
        match parts[1] {
            "TCP4" | "TCP6" | "UDP4" | "UDP6" => {
                let src_ip = match parts[2].parse::<IpAddr>() {
                    Ok(ip) => ip,
                    Err(e) => {
                        tracing::warn!(
                            "PROXY v1: Invalid source IP {}: {}",
                            crate::privacy::runtime_detail(parts[2]),
                            e
                        );
                        return 0;
                    }
                };

                let src_port = match parts[4].parse::<u16>() {
                    Ok(port) => port,
                    Err(e) => {
                        tracing::warn!(
                            "PROXY v1: Invalid source port {}: {}",
                            crate::privacy::runtime_detail(parts[4]),
                            e
                        );
                        return 0;
                    }
                };

                self.proxy_address = Some(SocketAddr::new(src_ip, src_port));
                tracing::debug!(
                    "PROXY v1: Client address is {}",
                    crate::privacy::runtime_address(self.proxy_address.expect("just assigned"))
                );
            }
            "UNKNOWN" => {
                tracing::debug!("PROXY v1: UNKNOWN protocol");
            }
            other => {
                log_unknown_protocol(crate::privacy::runtime_detail(other));
                return 0;
            }
        }

        header_len
    }

    /// Parse PROXY protocol v2 (binary format)
    ///
    /// Header structure (16 bytes minimum):
    /// - 12 bytes: signature
    /// - 1 byte: version (4 bits) + command (4 bits)
    /// - 1 byte: address family (4 bits) + transport protocol (4 bits)
    /// - 2 bytes: address data length (big endian)
    /// - N bytes: address data
    fn parse_proxy_v2(&mut self, msg: &[u8]) -> usize {
        if msg.len() < 16 {
            return 0;
        }

        let version_cmd = msg[12];
        let family_proto = msg[13];
        let addr_len = u16::from_be_bytes([msg[14], msg[15]]) as usize;

        let header_len = 16 + addr_len;
        if msg.len() < header_len {
            tracing::warn!("PROXY v2: Message too short for address data");
            return 0;
        }

        let version = (version_cmd >> 4) & 0x0F;
        let command = version_cmd & 0x0F;
        let family = (family_proto >> 4) & 0x0F;
        let protocol = family_proto & 0x0F;

        if version != 2 {
            tracing::warn!("PROXY v2: Invalid version {}", version);
            return 0;
        }

        // Command: 0 = LOCAL, 1 = PROXY
        if command == 0 {
            tracing::debug!("PROXY v2: LOCAL command (no client info)");
            return header_len;
        }

        if command != 1 {
            tracing::warn!("PROXY v2: Unknown command {}", command);
            return 0;
        }

        // Parse address based on family
        // Family: 0 = UNSPEC, 1 = INET (IPv4), 2 = INET6 (IPv6), 3 = UNIX
        // Protocol: 0 = UNSPEC, 1 = STREAM (TCP), 2 = DGRAM (UDP)
        let addr_data = &msg[16..header_len];

        match family {
            0 => {
                // AF_UNSPEC - no address
                tracing::debug!("PROXY v2: UNSPEC family (no client info)");
            }
            1 => {
                // AF_INET (IPv4)
                // 4 bytes src_ip + 4 bytes dst_ip + 2 bytes src_port + 2 bytes dst_port
                if addr_data.len() < 12 {
                    tracing::warn!("PROXY v2: IPv4 address data too short");
                    return 0;
                }

                let src_ip = Ipv4Addr::new(
                    addr_data[0], addr_data[1], addr_data[2], addr_data[3]
                );
                let src_port = u16::from_be_bytes([addr_data[8], addr_data[9]]);

                self.proxy_address = Some(SocketAddr::new(IpAddr::V4(src_ip), src_port));
                tracing::debug!(
                    "PROXY v2: IPv4 client address is {} (proto={})",
                    crate::privacy::runtime_address(self.proxy_address.expect("just assigned")),
                    protocol
                );
            }
            2 => {
                // AF_INET6 (IPv6)
                // 16 bytes src_ip + 16 bytes dst_ip + 2 bytes src_port + 2 bytes dst_port
                if addr_data.len() < 36 {
                    tracing::warn!("PROXY v2: IPv6 address data too short");
                    return 0;
                }

                let src_ip = Ipv6Addr::new(
                    u16::from_be_bytes([addr_data[0], addr_data[1]]),
                    u16::from_be_bytes([addr_data[2], addr_data[3]]),
                    u16::from_be_bytes([addr_data[4], addr_data[5]]),
                    u16::from_be_bytes([addr_data[6], addr_data[7]]),
                    u16::from_be_bytes([addr_data[8], addr_data[9]]),
                    u16::from_be_bytes([addr_data[10], addr_data[11]]),
                    u16::from_be_bytes([addr_data[12], addr_data[13]]),
                    u16::from_be_bytes([addr_data[14], addr_data[15]]),
                );
                let src_port = u16::from_be_bytes([addr_data[32], addr_data[33]]);

                self.proxy_address = Some(SocketAddr::new(IpAddr::V6(src_ip), src_port));
                tracing::debug!(
                    "PROXY v2: IPv6 client address is {} (proto={})",
                    crate::privacy::runtime_address(self.proxy_address.expect("just assigned")),
                    protocol
                );
            }
            3 => {
                // AF_UNIX - not supported for our use case
                tracing::warn!("PROXY v2: UNIX family not supported");
            }
            _ => {
                tracing::warn!("PROXY v2: Unknown address family {}", family);
                return 0;
            }
        }

        header_len
    }

    /// Get the parsed proxy address (the real client address)
    pub fn get_proxy_address(&self) -> Option<SocketAddr> {
        self.proxy_address
    }

    /// Reset the handler state
    pub fn reset(&mut self) {
        self.proxy_address = None;
    }
}

/// Log an untrusted PROXY protocol token only through a deferred privacy wrapper.
/// Kept separate so tests exercise the production emission boundary.
pub(crate) fn log_unknown_protocol(protocol: impl Display) {
    tracing::warn!("PROXY v1: Unknown protocol '{}'", protocol);
}

impl Default for ProxyServerHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_proxy_v1_tcp4() {
        let mut handler = ProxyServerHandler::new();
        let msg = b"PROXY TCP4 192.168.1.100 10.0.0.1 56789 443\r\n";

        let consumed = handler.channel_read(msg);
        assert_eq!(consumed, msg.len());

        let addr = handler.get_proxy_address().unwrap();
        assert_eq!(addr.ip().to_string(), "192.168.1.100");
        assert_eq!(addr.port(), 56789);
    }

    #[test]
    fn test_proxy_v1_tcp6() {
        let mut handler = ProxyServerHandler::new();
        let msg = b"PROXY TCP6 2001:db8::1 2001:db8::2 56789 443\r\n";

        let consumed = handler.channel_read(msg);
        assert_eq!(consumed, msg.len());

        let addr = handler.get_proxy_address().unwrap();
        assert_eq!(addr.ip().to_string(), "2001:db8::1");
        assert_eq!(addr.port(), 56789);
    }

    #[test]
    fn test_proxy_v1_unknown() {
        let mut handler = ProxyServerHandler::new();
        let msg = b"PROXY UNKNOWN\r\n";

        let consumed = handler.channel_read(msg);
        assert_eq!(consumed, msg.len());
        assert!(handler.get_proxy_address().is_none());
    }

    #[test]
    fn test_proxy_v2_ipv4() {
        let mut handler = ProxyServerHandler::new();
        // Build a v2 header: sig(12) + version/cmd(1) + family/proto(1) + len(2) + addrs(12)
        let mut msg = Vec::new();
        msg.extend_from_slice(PROXY_V2_SIGNATURE);
        msg.push(0x21); // version 2, PROXY command
        msg.push(0x11); // INET family, STREAM protocol
        msg.extend_from_slice(&12u16.to_be_bytes()); // address length
        msg.extend_from_slice(&[192, 168, 1, 100]); // src IP
        msg.extend_from_slice(&[10, 0, 0, 1]);      // dst IP
        msg.extend_from_slice(&56789u16.to_be_bytes()); // src port
        msg.extend_from_slice(&443u16.to_be_bytes());   // dst port

        let consumed = handler.channel_read(&msg);
        assert_eq!(consumed, msg.len());

        let addr = handler.get_proxy_address().unwrap();
        assert_eq!(addr.ip().to_string(), "192.168.1.100");
        assert_eq!(addr.port(), 56789);
    }

    #[test]
    fn test_proxy_v2_local() {
        let mut handler = ProxyServerHandler::new();
        // Build a v2 header with LOCAL command
        let mut msg = Vec::new();
        msg.extend_from_slice(PROXY_V2_SIGNATURE);
        msg.push(0x20); // version 2, LOCAL command
        msg.push(0x00); // UNSPEC
        msg.extend_from_slice(&0u16.to_be_bytes()); // no address

        let consumed = handler.channel_read(&msg);
        assert_eq!(consumed, msg.len());
        assert!(handler.get_proxy_address().is_none());
    }

    #[test]
    fn test_no_proxy_header() {
        let mut handler = ProxyServerHandler::new();
        let msg = b"Hello, World!";

        let consumed = handler.channel_read(msg);
        assert_eq!(consumed, 0);
        assert!(handler.get_proxy_address().is_none());
    }
}
