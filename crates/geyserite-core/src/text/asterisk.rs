//! Hides addresses in dumps.
//!
//! Ported from: org/geysermc/geyser/text/AsteriskSerializer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/AsteriskSerializer.java

use std::net::{IpAddr, SocketAddr};

const HIDDEN: &str = "***";
const NON_SENSITIVE_ADDRESSES: [&str; 6] = ["", "0.0.0.0", "localhost", "127.0.0.1", "auto", "unknown"];

/// The address, unless it says where somebody is. That includes every host name.
pub fn censor_ip(address: &str) -> &str {
    let harmless = NON_SENSITIVE_ADDRESSES.iter().any(|known| known.eq_ignore_ascii_case(address))
        || address.parse().is_ok_and(|address| !is_sensitive(address));
    if harmless {
        address
    } else {
        HIDDEN
    }
}

/// An address with its port, which stays.
pub fn censor_endpoint(endpoint: SocketAddr) -> String {
    match endpoint.ip() {
        address if !is_sensitive(address) => endpoint.to_string(),
        IpAddr::V6(_) => format!("[{HIDDEN}]:{}", endpoint.port()),
        IpAddr::V4(_) => format!("{HIDDEN}:{}", endpoint.port()),
    }
}

fn is_sensitive(address: IpAddr) -> bool {
    let site_local = match address {
        IpAddr::V4(address) => address.is_private(),
        IpAddr::V6(address) => address.segments()[0] & 0xffc0 == 0xfec0,
    };
    !address.is_unspecified() && !address.is_loopback() && !site_local
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_only_what_is_public() {
        for shown in
            ["", "0.0.0.0", "LOCALHOST", "127.0.0.1", "::1", "::", "10.1.2.3", "172.16.0.1", "192.168.1.1", "auto"]
        {
            assert_eq!(censor_ip(shown), shown);
        }
        for hidden in ["198.51.100.1", "2001:db8::1", "172.32.0.1", "fe80::1", "play.example.com"] {
            assert_eq!(censor_ip(hidden), "***", "{hidden}");
        }
        for (endpoint, shown) in [
            ("198.51.100.1:19133", "***:19133"),
            ("[2001:db8::1]:19133", "[***]:19133"),
            ("192.168.1.1:19133", "192.168.1.1:19133"),
        ] {
            assert_eq!(censor_endpoint(endpoint.parse().unwrap()), shown);
        }
    }
}
