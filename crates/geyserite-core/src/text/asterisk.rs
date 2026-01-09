//! Asterisk serializer for censoring sensitive information
//!
//! Ported from: org/geysermc/geyser/text/AsteriskSerializer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/text/AsteriskSerializer.java
//!
//! Used to hide sensitive IP addresses in logs and configuration dumps.

use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};

/// Global flag to show sensitive information
static SHOW_SENSITIVE: AtomicBool = AtomicBool::new(false);

/// Non-sensitive addresses that don't need to be hidden
pub const NON_SENSITIVE_ADDRESSES: &[&str] = &[
    "",
    "0.0.0.0",
    "localhost",
    "127.0.0.1",
    "auto",
    "unknown",
];

/// Set whether to show sensitive information
pub fn set_show_sensitive(show: bool) {
    SHOW_SENSITIVE.store(show, Ordering::SeqCst);
}

/// Get whether to show sensitive information
pub fn show_sensitive() -> bool {
    SHOW_SENSITIVE.load(Ordering::SeqCst)
}

/// Check if an IP address is considered sensitive
pub fn is_sensitive_ip(ip: &str) -> bool {
    // Check against non-sensitive addresses
    for &addr in NON_SENSITIVE_ADDRESSES {
        if addr.eq_ignore_ascii_case(ip) {
            return false;
        }
    }

    // Try to parse as IP and check if local
    if let Ok(parsed) = ip.parse::<IpAddr>() {
        match parsed {
            IpAddr::V4(v4) => {
                // Site-local: 10.x.x.x, 172.16-31.x.x, 192.168.x.x
                if v4.is_private() || v4.is_loopback() {
                    return false;
                }
            }
            IpAddr::V6(v6) => {
                // Loopback ::1
                if v6.is_loopback() {
                    return false;
                }
                // Check for link-local (fe80::/10) - approximate check
                let segments = v6.segments();
                if segments[0] & 0xffc0 == 0xfe80 {
                    return false;
                }
            }
        }
    }

    true
}

/// Censor a string if it contains a sensitive IP
pub fn censor_if_sensitive(value: &str) -> String {
    if show_sensitive() || !is_sensitive_ip(value) {
        value.to_string()
    } else {
        "***".to_string()
    }
}

/// Serialize a string, censoring if sensitive
pub fn serialize_string(value: &str) -> String {
    censor_if_sensitive(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_non_sensitive_addresses() {
        assert!(!is_sensitive_ip(""));
        assert!(!is_sensitive_ip("localhost"));
        assert!(!is_sensitive_ip("127.0.0.1"));
        assert!(!is_sensitive_ip("0.0.0.0"));
        assert!(!is_sensitive_ip("auto"));
    }

    #[test]
    fn test_private_addresses() {
        assert!(!is_sensitive_ip("10.0.0.1"));
        assert!(!is_sensitive_ip("192.168.1.1"));
        assert!(!is_sensitive_ip("172.16.0.1"));
    }

    #[test]
    fn test_public_addresses() {
        assert!(is_sensitive_ip("8.8.8.8"));
        assert!(is_sensitive_ip("1.1.1.1"));
    }

    #[test]
    fn test_censor() {
        set_show_sensitive(false);
        assert_eq!(censor_if_sensitive("8.8.8.8"), "***");
        assert_eq!(censor_if_sensitive("localhost"), "localhost");
        
        set_show_sensitive(true);
        assert_eq!(censor_if_sensitive("8.8.8.8"), "8.8.8.8");
        
        // Reset for other tests
        set_show_sensitive(false);
    }
}
