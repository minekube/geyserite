//! The one spelling of a provider's origin that every signed URL uses.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderOrigin.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderOrigin.java

use std::net::{Ipv4Addr, Ipv6Addr};

const LOOPBACK: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// Lowercases a configured origin and drops its default port or trailing slash. The result has to
/// be canonical, so nothing else is repaired.
pub(super) fn canonicalize(url: &str) -> Result<String, String> {
    let (scheme, rest) = url.split_once("://").ok_or("Invalid provider origin")?;
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if authority.contains(['/', '@', '?', '#']) {
        return Err("Invalid provider origin".to_owned());
    }
    let scheme = scheme.to_ascii_lowercase();
    let default_port = if scheme == "https" { ":443" } else { ":80" };
    let authority = authority.to_ascii_lowercase();
    let host = authority.strip_suffix(default_port).unwrap_or(&authority);
    let origin = format!("{scheme}://{host}");
    if is_canonical(&origin) {
        Ok(origin)
    } else if scheme != "https" {
        Err("HTTPS provider required".to_owned())
    } else {
        Err("Provider origin is not canonical".to_owned())
    }
}

/// HTTPS, or HTTP on this machine. Names are plain ASCII, as two spellings of a name could
/// otherwise sign two different things.
pub(super) fn is_canonical(origin: &str) -> bool {
    let (secure, authority) = match (origin.strip_prefix("https://"), origin.strip_prefix("http://")) {
        (Some(authority), _) => (true, authority),
        (_, Some(authority)) => (false, authority),
        _ => return false,
    };
    let (host, port) = split(authority);
    let valid_host = match host.strip_prefix('[').and_then(|host| host.strip_suffix(']')) {
        Some(address) => is_ipv6(address),
        None => host.parse::<Ipv4Addr>().is_ok() || is_name(host),
    };
    let default_port = if secure { 443 } else { 80 };
    origin.len() <= 2048
        && valid_host
        && (port.is_empty() || port_of(port).is_some_and(|port| port != default_port))
        && (secure || LOOPBACK.contains(&host))
}

/// Whether the provider runs on this machine.
pub(super) fn is_loopback(origin: &str) -> bool {
    origin.split_once("://").is_some_and(|(_, authority)| LOOPBACK.contains(&split(authority).0))
}

/// The host, and the port with its colon.
fn split(authority: &str) -> (&str, &str) {
    let host_end = match authority.find(']') {
        Some(end) if authority.starts_with('[') => end + 1,
        _ => authority.find(':').unwrap_or(authority.len()),
    };
    authority.split_at(host_end)
}

fn port_of(port: &str) -> Option<u16> {
    let digits = port.strip_prefix(':')?;
    let plain = !digits.starts_with('0') && digits.bytes().all(|digit| digit.is_ascii_digit());
    digits.parse().ok().filter(|_| plain)
}

fn is_name(host: &str) -> bool {
    let allowed = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    host.len() <= 253
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && label.bytes().all(allowed)
                && !label.starts_with('-')
                && !label.ends_with('-')
                && !label.starts_with("xn--")
        })
        // Some parsers read a name whose last label starts with a digit as an address
        && host.rsplit('.').next().is_some_and(|last| last.starts_with(|c: char| c.is_ascii_lowercase()))
}

fn is_ipv6(host: &str) -> bool {
    let Ok(address) = host.parse::<Ipv6Addr>() else {
        return false;
    };
    // Rust writes the last half of a mapped address in the IPv4 form
    let canonical = match address.segments() {
        [0, 0, 0, 0, 0, 0xffff, high, low] => format!("::ffff:{high:x}:{low:x}"),
        _ => address.to_string(),
    };
    host == canonical
}

/// Ported from: org/cloudburstmc/netty/signaling/ProviderOriginTest.java
#[cfg(test)]
mod tests {
    use super::super::testing::fixture;
    use super::*;

    #[test]
    fn every_shared_origin_is_accepted_or_not() {
        let fixtures = fixture("origins");
        let vectors = fixtures["vectors"].as_array().unwrap();
        assert!(vectors.len() > 100);
        for vector in vectors {
            let origin = vector["origin"].as_str().unwrap();
            assert_eq!(is_canonical(origin), vector["accepted"].as_bool().unwrap(), "{origin}");
        }
    }

    #[test]
    fn writes_one_origin_however_it_is_spelled() {
        for (configured, origin) in [
            ("https://provider.example", "https://provider.example"),
            ("HTTPS://Provider.Example:443/", "https://provider.example"),
            ("https://provider.example:8443", "https://provider.example:8443"),
            ("http://localhost:8080", "http://localhost:8080"),
            ("http://localhost:80", "http://localhost"),
            ("http://127.0.0.1", "http://127.0.0.1"),
            ("http://[::1]:8080", "http://[::1]:8080"),
        ] {
            assert_eq!(canonicalize(configured).as_deref(), Ok(origin));
        }
    }

    #[test]
    fn refuses_what_is_more_than_an_origin_or_not_one() {
        for configured in [
            "http://provider.example",
            "ftp://provider.example",
            "https://user@provider.example",
            "https://provider.example#fragment",
            "https://provider.example?query=1",
            "https://provider.example/v1",
            "/relative",
            "https://xn--bcher-kva.example",
            "https://[2001:DB8:0:0::1]",
            "https://010.0.0.1",
            "https://example.com.",
        ] {
            assert!(canonicalize(configured).is_err(), "{configured}");
        }
    }
}
