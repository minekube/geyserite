//! What the player typed in to join, or the link they followed
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/util/JoinAddress.java

use std::net::Ipv6Addr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinAddress {
    pub host: String,
    pub port: u16,
}

impl JoinAddress {
    /// Reads things like `play.example.com:19132`, `[::1]:19132`, `::1` and
    /// `https://play.example.com/join`. A port that is missing or wrong becomes the default one.
    ///
    /// NetherNet clients send the link of the signaling with the port once more,
    /// `http://play.example.com:19132:19132`. The first port counts.
    pub fn parse(text: &str, default_port: u16) -> Self {
        let mut rest = text.trim();
        let mut default_port = default_port;
        if let Some((scheme, address)) = rest.split_once("://").filter(|(scheme, _)| is_scheme(scheme)) {
            rest = address;
            default_port = match scheme.to_ascii_lowercase().as_str() {
                "http" => 80,
                "https" => 443,
                _ => default_port,
            };
        }
        rest = rest.split(['/', '?', '#']).next().unwrap_or_default();
        rest = rest.rsplit_once('@').map_or(rest, |(_, address)| address);

        let (host, port) = split(rest);
        Self { host: host.to_owned(), port: port.and_then(parse_port).unwrap_or(default_port) }
    }
}

/// The host, and the text of the port if there is one
fn split(address: &str) -> (&str, Option<&str>) {
    if let Some((host, rest)) = address.strip_prefix('[').and_then(|address| address.split_once(']')) {
        return (host, first_port(rest));
    }
    let (Some(first), Some(last)) = (address.find(':'), address.rfind(':')) else { return (address, None) };
    if first != last {
        // Without brackets, the last part is a port if the rest is complete without it
        if is_ipv6(&address[..last]) {
            return (&address[..last], Some(&address[last + 1..]));
        }
        if is_ipv6(address) {
            return (address, None);
        }
    }
    (&address[..first], first_port(&address[first..]))
}

fn first_port(rest: &str) -> Option<&str> {
    rest.strip_prefix(':')?.split(':').next()
}

fn parse_port(port: &str) -> Option<u16> {
    let is_number = (1..=5).contains(&port.len()) && port.bytes().all(|digit| digit.is_ascii_digit());
    port.parse().ok().filter(|port| is_number && *port != 0)
}

fn is_scheme(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_alphabetic())
        && text.chars().all(|char| char.is_ascii_alphanumeric() || matches!(char, '+' | '-' | '.'))
}

/// Also with a zone like `fe80::1%en0`
fn is_ipv6(text: &str) -> bool {
    let address = text.split_once('%').map_or(text, |(address, _)| address);
    address.parse::<Ipv6Addr>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_write_an_address_has_a_host_and_a_port() {
        for (text, host, port) in [
            ("play.example.com:19133", "play.example.com", 19133),
            (" play.example.com ", "play.example.com", 1),
            ("127.0.0.1:2202", "127.0.0.1", 2202),
            ("[::1]:19133", "::1", 19133),
            ("[::1]", "::1", 1),
            ("::1", "::1", 1),
            ("fe80::1%en0", "fe80::1%en0", 1),
            ("fe80::1:19133", "fe80::1", 19133),
            ("6e9:c755:4eff:5f13:9b4c:4b21:9df2:6a73:19133", "6e9:c755:4eff:5f13:9b4c:4b21:9df2:6a73", 19133),
            ("http://play.example.com:19132:19133", "play.example.com", 19132),
            ("http://play.example.com", "play.example.com", 80),
            ("HTTPS://user:secret@play.example.com/join?a=b", "play.example.com", 443),
            ("minecraft://play.example.com#a", "play.example.com", 1),
            ("play.example.com:0", "play.example.com", 1),
            ("play.example.com:70000", "play.example.com", 1),
            ("play.example.com:+80", "play.example.com", 1),
            ("play.example.com:", "play.example.com", 1),
            ("", "", 1),
        ] {
            assert_eq!(JoinAddress::parse(text, 1), JoinAddress { host: host.to_owned(), port }, "{text}");
        }
    }
}
