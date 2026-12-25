//! Reads the PROXY protocol header a proxy puts in front of what it forwards.
//!
//! Ported from: org/cloudburstmc/netty/util/ProxyProtocolDecoder.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/util/ProxyProtocolDecoder.java

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

const BINARY_PREFIX: [u8; 12] = [0x0d, 0x0a, 0x0d, 0x0a, 0x00, 0x0d, 0x0a, 0x51, 0x55, 0x49, 0x54, 0x0a];
const TEXT_PREFIX: &[u8] = b"PROXY";
/// No header is shorter, and only from here on it can be told from anything else.
const MIN_LENGTH: usize = 13;
const BINARY_HEADER_LENGTH: usize = 16;
const MAX_TEXT_LENGTH: usize = 108;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// The client. `None` if the proxy speaks for itself, or does not know.
    pub source: Option<SocketAddr>,
    /// Bytes the header takes, the forwarded data comes after them.
    pub length: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HeaderError {
    #[error("there is no header")]
    Missing,
    /// Only a stream can still deliver the rest.
    #[error("the header is cut off")]
    Incomplete,
    #[error("{0}")]
    Malformed(&'static str),
}

/// Reads the header at the start of `data`.
pub fn decode(data: &[u8]) -> Result<Header, HeaderError> {
    if data.starts_with(&BINARY_PREFIX) && data.len() >= MIN_LENGTH {
        decode_binary(data)
    } else if data.starts_with(TEXT_PREFIX) && data.len() >= MIN_LENGTH {
        decode_text(data)
    } else if BINARY_PREFIX.starts_with(&data[..data.len().min(BINARY_PREFIX.len())])
        || TEXT_PREFIX.starts_with(&data[..data.len().min(TEXT_PREFIX.len())])
    {
        Err(HeaderError::Incomplete)
    } else {
        Err(HeaderError::Missing)
    }
}

/// Version 2.
fn decode_binary(data: &[u8]) -> Result<Header, HeaderError> {
    if data.len() < BINARY_HEADER_LENGTH {
        return Err(HeaderError::Incomplete);
    }
    let address_length = usize::from(u16::from_be_bytes([data[14], data[15]]));
    let length = BINARY_HEADER_LENGTH + address_length;
    let Some(addresses) = data.get(BINARY_HEADER_LENGTH..length) else {
        return Err(HeaderError::Incomplete);
    };
    if data[12] >> 4 != 2 {
        return Err(HeaderError::Malformed("unknown version of the binary header"));
    }
    let source = match (data[12] & 0x0f, data[13]) {
        // The proxy itself, such as a health check
        (0, _) => None,
        (1, 0x00) => None,
        // Unix sockets, which have no address a player could have
        (1, 0x31 | 0x32) if address_length >= 216 => None,
        (1, 0x11 | 0x12) => match addresses {
            [a, b, c, d, _, _, _, _, high, low, _, _, ..] => {
                Some(SocketAddr::from((Ipv4Addr::new(*a, *b, *c, *d), u16::from_be_bytes([*high, *low]))))
            }
            _ => return Err(HeaderError::Malformed("incomplete IPv4 addresses")),
        },
        (1, 0x21 | 0x22) if address_length >= 36 => {
            let ip: [u8; 16] = addresses[..16].try_into().expect("16 bytes");
            Some(SocketAddr::from((Ipv6Addr::from(ip), u16::from_be_bytes([addresses[32], addresses[33]]))))
        }
        (1, 0x21 | 0x22 | 0x31 | 0x32) => return Err(HeaderError::Malformed("incomplete addresses")),
        (1, _) => return Err(HeaderError::Malformed("unknown address family")),
        _ => return Err(HeaderError::Malformed("unknown command")),
    };
    Ok(Header { source, length })
}

/// Version 1.
fn decode_text(data: &[u8]) -> Result<Header, HeaderError> {
    let window = &data[..data.len().min(MAX_TEXT_LENGTH + 2)];
    let Some(end) = window.windows(2).position(|pair| pair == b"\r\n") else {
        return Err(if data.len() > MAX_TEXT_LENGTH + 1 {
            HeaderError::Malformed("the text header is too long")
        } else {
            HeaderError::Incomplete
        });
    };
    let length = end + 2;
    let line = std::str::from_utf8(&data[..end]).map_err(|_| HeaderError::Malformed("the text header is no text"))?;
    let parts: Vec<&str> = line.split(' ').collect();
    if parts[0] != "PROXY" {
        return Err(HeaderError::Malformed("unknown identifier"));
    }
    let source = match parts[1..] {
        ["UNKNOWN", ..] => None,
        [protocol @ ("TCP4" | "TCP6"), source, destination, source_port, destination_port] => {
            let ipv4 = protocol == "TCP4";
            let ip = |text: &str| text.parse::<IpAddr>().ok().filter(|ip| ip.is_ipv4() == ipv4);
            let port = |text: &str| text.parse::<u16>().ok().filter(|port| *port != 0);
            match (ip(source), ip(destination), port(source_port), port(destination_port)) {
                (Some(ip), Some(_), Some(port), Some(_)) => Some(SocketAddr::new(ip, port)),
                _ => return Err(HeaderError::Malformed("invalid address or port")),
            }
        }
        _ => return Err(HeaderError::Malformed("unsupported protocol or wrong number of values")),
    };
    Ok(Header { source, length })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binary(command: u8, family: u8, addresses: &[u8]) -> Vec<u8> {
        let length = (addresses.len() as u16).to_be_bytes();
        [&BINARY_PREFIX[..], &[0x20 | command, family], &length, addresses].concat()
    }

    #[test]
    fn reads_who_a_proxy_speaks_for() {
        let mut data = binary(1, 0x12, &[203, 0, 113, 7, 127, 0, 0, 1, 0x9c, 0xbb, 0x4a, 0xbc]);
        data.extend(b"payload");
        assert_eq!(decode(&data), Ok(Header { source: "203.0.113.7:40123".parse().ok(), length: 28 }));

        let mut addresses = "2001:db8::7".parse::<Ipv6Addr>().unwrap().octets().to_vec();
        addresses.extend([0; 16]);
        addresses.extend([0x9c, 0xbb, 0x4a, 0xbc]);
        addresses.extend([4, 0, 1, 9]); // An extra value
        let data = binary(1, 0x21, &addresses);
        assert_eq!(decode(&data), Ok(Header { source: "[2001:db8::7]:40123".parse().ok(), length: 56 }));

        let text = b"PROXY TCP4 203.0.113.7 127.0.0.1 40123 19132\r\nGET /";
        assert_eq!(decode(text), Ok(Header { source: "203.0.113.7:40123".parse().ok(), length: 46 }));
        let text = b"PROXY TCP6 2001:db8::7 ::1 40123 19132\r\n";
        assert_eq!(decode(text), Ok(Header { source: "[2001:db8::7]:40123".parse().ok(), length: 40 }));
    }

    #[test]
    fn a_local_header_decodes_without_an_address() {
        assert_eq!(decode(&binary(0, 0, &[])), Ok(Header { source: None, length: 16 }));
        assert_eq!(decode(&binary(1, 0, &[])), Ok(Header { source: None, length: 16 }));
        assert_eq!(decode(b"PROXY UNKNOWN\r\n"), Ok(Header { source: None, length: 15 }));
    }

    #[test]
    fn a_plain_datagram_is_no_header() {
        // An unconnected ping: past the 13 bytes a header needs, but it does not start like one
        assert_eq!(decode(&[&[1][..], &[0; 32]].concat()), Err(HeaderError::Missing));
        assert_eq!(decode(b"GET / HTTP/1.1\r\n\r\n"), Err(HeaderError::Missing));
    }

    #[test]
    fn a_header_cut_off_anywhere_is_incomplete() {
        for data in [
            binary(1, 0x12, &[203, 0, 113, 7, 127, 0, 0, 1, 0x9c, 0xbb, 0x4a, 0xbc]),
            b"PROXY TCP4 203.0.113.7 127.0.0.1 40123 19132\r\n".to_vec(),
        ] {
            for length in 0..data.len() {
                assert_eq!(decode(&data[..length]), Err(HeaderError::Incomplete), "{length}");
            }
        }
    }

    #[test]
    fn refuses_broken_headers() {
        let long = [&b"PROXY TCP4 "[..], &[b'1'; 200]].concat();
        for data in [
            binary(2, 0x12, &[0; 12]),
            binary(1, 0x55, &[0; 12]),
            binary(1, 0x12, &[0; 11]),
            binary(1, 0x21, &[0; 35]),
            binary(1, 0x31, &[0; 215]),
            [&BINARY_PREFIX[..], &[0x11, 0x12, 0, 0]].concat(),
            long,
            b"PROXYTCP4 203.0.113.7 127.0.0.1 40123 19132\r\n".to_vec(),
            b"PROXY UDP4 203.0.113.7 127.0.0.1 40123 19132\r\n".to_vec(),
            b"PROXY TCP4 203.0.113.7 127.0.0.1 0 19132\r\n".to_vec(),
            b"PROXY TCP4 2001:db8::7 ::1 40123 19132\r\n".to_vec(),
            b"PROXY TCP4 203.0.113.7 127.0.0.1 40123\r\n".to_vec(),
        ] {
            assert!(matches!(decode(&data), Err(HeaderError::Malformed(_))), "{data:?}");
        }
    }
}
