//! CIDR matching for IP address whitelisting
//!
//! Ported from: org/geysermc/geyser/network/CIDRMatcher.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/CIDRMatcher.java
//!
//! Based on TCPShield's implementation, licensed under MIT.

use std::net::IpAddr;

/// CIDR matcher for IP address filtering
///
/// Supports both IPv4 and IPv6 addresses with optional CIDR notation.
/// Examples: "192.168.1.0/24", "10.0.0.1", "2001:db8::/32"
#[derive(Debug, Clone)]
pub struct CIDRMatcher {
    /// The base IP address of the CIDR block
    cidr_address: IpAddr,
    /// Number of bits in the network mask (-1 for exact match)
    mask_bits: i32,
    /// Number of full bytes to compare
    mask_bytes: usize,
    /// Whether this is a simple exact match (no subnet)
    simple_cidr: bool,
}

impl CIDRMatcher {
    /// Create a new CIDR matcher from an IP address string
    ///
    /// # Arguments
    /// * `ip_address` - IP address optionally with CIDR notation (e.g., "192.168.1.0/24")
    ///
    /// # Returns
    /// * `Ok(CIDRMatcher)` - Successfully parsed matcher
    /// * `Err(String)` - Parse error
    pub fn new(ip_address: &str) -> Result<Self, String> {
        let (parsed_ip, mask_bits, simple_cidr) = if let Some((ip, mask)) = ip_address.split_once('/') {
            let bits: i32 = mask.parse().map_err(|e| format!("Invalid mask: {}", e))?;
            (ip, bits, bits == 32 || bits == 128)
        } else {
            (ip_address, -1, true)
        };

        let cidr_address: IpAddr = parsed_ip
            .parse()
            .map_err(|e| format!("Invalid IP address '{}': {}", parsed_ip, e))?;

        // Validate mask bits for address type
        let max_bits = if cidr_address.is_ipv4() { 32 } else { 128 };
        if mask_bits > max_bits {
            return Err(format!(
                "Mask bits {} exceeds maximum {} for address type",
                mask_bits, max_bits
            ));
        }

        let mask_bytes = if simple_cidr {
            0
        } else {
            (mask_bits / 8) as usize
        };

        Ok(Self {
            cidr_address,
            mask_bits,
            mask_bytes,
            simple_cidr,
        })
    }

    /// Check if an IP address matches this CIDR block
    ///
    /// # Arguments
    /// * `address` - The IP address to check
    ///
    /// # Returns
    /// * `true` if the address matches the CIDR block
    /// * `false` if it doesn't match
    pub fn matches(&self, address: &IpAddr) -> bool {
        // Check if IP is same type (IPv4 vs IPv6)
        match (&self.cidr_address, address) {
            (IpAddr::V4(_), IpAddr::V6(_)) | (IpAddr::V6(_), IpAddr::V4(_)) => {
                return false;
            }
            _ => {}
        }

        // Simple exact match
        if self.simple_cidr {
            return address == &self.cidr_address;
        }

        let address_bytes = match address {
            IpAddr::V4(v4) => v4.octets().to_vec(),
            IpAddr::V6(v6) => v6.octets().to_vec(),
        };

        let required_bytes = match &self.cidr_address {
            IpAddr::V4(v4) => v4.octets().to_vec(),
            IpAddr::V6(v6) => v6.octets().to_vec(),
        };

        // Compare full bytes
        for i in 0..self.mask_bytes {
            if address_bytes[i] != required_bytes[i] {
                return false;
            }
        }

        // Check remaining bits in the partial byte
        let final_byte = (0xFF00u16 >> (self.mask_bits & 0x07)) as u8;
        if final_byte != 0 && self.mask_bytes < address_bytes.len() {
            return (address_bytes[self.mask_bytes] & final_byte)
                == (required_bytes[self.mask_bytes] & final_byte);
        }

        true
    }
}

/// Check if an IP address matches any of the given CIDR matchers
pub fn matches_any(matchers: &[CIDRMatcher], address: &IpAddr) -> bool {
    matchers.iter().any(|m| m.matches(address))
}

/// Parse a list of CIDR strings into matchers, logging any errors
pub fn parse_cidr_list(addresses: &[String]) -> Vec<CIDRMatcher> {
    addresses
        .iter()
        .filter_map(|addr| {
            match CIDRMatcher::new(addr) {
                Ok(matcher) => Some(matcher),
                Err(e) => {
                    tracing::warn!("Invalid CIDR address '{}': {}", addr, e);
                    None
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exact_ipv4_match() {
        let matcher = CIDRMatcher::new("192.168.1.1").unwrap();
        assert!(matcher.matches(&"192.168.1.1".parse().unwrap()));
        assert!(!matcher.matches(&"192.168.1.2".parse().unwrap()));
    }

    #[test]
    fn test_cidr_ipv4_match() {
        let matcher = CIDRMatcher::new("192.168.1.0/24").unwrap();
        assert!(matcher.matches(&"192.168.1.1".parse().unwrap()));
        assert!(matcher.matches(&"192.168.1.255".parse().unwrap()));
        assert!(!matcher.matches(&"192.168.2.1".parse().unwrap()));
    }

    #[test]
    fn test_cidr_ipv4_16() {
        let matcher = CIDRMatcher::new("10.0.0.0/8").unwrap();
        assert!(matcher.matches(&"10.0.0.1".parse().unwrap()));
        assert!(matcher.matches(&"10.255.255.255".parse().unwrap()));
        assert!(!matcher.matches(&"11.0.0.1".parse().unwrap()));
    }

    #[test]
    fn test_ipv4_ipv6_mismatch() {
        let matcher = CIDRMatcher::new("192.168.1.0/24").unwrap();
        assert!(!matcher.matches(&"::1".parse().unwrap()));
    }

    #[test]
    fn test_exact_ipv6_match() {
        let matcher = CIDRMatcher::new("::1").unwrap();
        assert!(matcher.matches(&"::1".parse().unwrap()));
        assert!(!matcher.matches(&"::2".parse().unwrap()));
    }

    #[test]
    fn test_parse_invalid_cidr() {
        assert!(CIDRMatcher::new("not-an-ip").is_err());
        assert!(CIDRMatcher::new("192.168.1.0/abc").is_err());
        assert!(CIDRMatcher::new("192.168.1.0/33").is_err()); // Too many bits for IPv4
    }

    #[test]
    fn test_parse_cidr_list() {
        let addresses = vec![
            "192.168.1.0/24".to_string(),
            "10.0.0.1".to_string(),
            "invalid".to_string(), // Should be skipped
        ];
        let matchers = parse_cidr_list(&addresses);
        assert_eq!(matchers.len(), 2);
    }

    #[test]
    fn test_matches_any() {
        let matchers = parse_cidr_list(&vec![
            "192.168.1.0/24".to_string(),
            "10.0.0.0/8".to_string(),
        ]);
        assert!(matches_any(&matchers, &"192.168.1.50".parse().unwrap()));
        assert!(matches_any(&matchers, &"10.1.2.3".parse().unwrap()));
        assert!(!matches_any(&matchers, &"172.16.0.1".parse().unwrap()));
    }
}
