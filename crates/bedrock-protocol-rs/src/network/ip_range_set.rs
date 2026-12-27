//! A set of addresses and CIDR ranges, such as the proxies allowed to speak for a client.
//!
//! Ported from: org/cloudburstmc/netty/util/nethernet/IpRangeSet.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/util/nethernet/IpRangeSet.java

use std::fmt;
use std::io;
use std::net::IpAddr;

use tokio::net::lookup_host;
use tracing::warn;

/// Matches nothing unless something was configured.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IpRangeSet {
    ranges: Vec<IpRange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IpRange {
    address: IpAddr,
    prefix: u8,
}

impl IpRangeSet {
    /// Reads addresses, CIDR ranges and host names. What is none of these is logged and left out.
    pub async fn parse<S: AsRef<str>>(entries: &[S]) -> Self {
        let mut ranges = Vec::with_capacity(entries.len());
        for entry in entries.iter().map(|entry| entry.as_ref().trim()).filter(|entry| !entry.is_empty()) {
            match parse_entry(entry).await {
                Ok(parsed) => ranges.extend(parsed),
                Err(error) => warn!("Ignoring {entry}, which is not an address or CIDR range: {error}"),
            }
        }
        Self { ranges }
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn contains(&self, address: IpAddr) -> bool {
        let address = address.to_canonical();
        self.ranges.iter().any(|range| range.contains(address))
    }
}

async fn parse_entry(entry: &str) -> io::Result<Vec<IpRange>> {
    let Some((host, prefix)) = entry.rsplit_once('/') else {
        // An address covers itself only, and a name everything it stands for
        return Ok(resolve(entry)
            .await?
            .into_iter()
            .map(|address| IpRange { address, prefix: bits(address) })
            .collect());
    };
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "the prefix is no length of an address");
    let prefix = prefix.trim().parse().map_err(|_| invalid())?;
    if prefix > 128 {
        return Err(invalid());
    }
    let address = resolve(host).await?[0];
    if prefix > bits(address) {
        return Err(invalid());
    }
    Ok(vec![IpRange { address, prefix }])
}

/// The addresses of a host, at least one.
async fn resolve(host: &str) -> io::Result<Vec<IpAddr>> {
    let host = host.strip_prefix('[').and_then(|host| host.strip_suffix(']')).unwrap_or(host);
    if let Ok(address) = host.parse::<IpAddr>() {
        return Ok(vec![address.to_canonical()]);
    }
    let addresses: Vec<IpAddr> = lookup_host((host, 0)).await?.map(|address| address.ip().to_canonical()).collect();
    if addresses.is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "the name has no address"));
    }
    Ok(addresses)
}

fn bits(address: IpAddr) -> u8 {
    if address.is_ipv4() {
        32
    } else {
        128
    }
}

impl IpRange {
    fn contains(&self, address: IpAddr) -> bool {
        let host_bits = u32::from(bits(self.address) - self.prefix);
        match (self.address, address) {
            // Shifting out every bit leaves nothing to differ
            (IpAddr::V4(range), IpAddr::V4(address)) => {
                (range.to_bits() ^ address.to_bits()).checked_shr(host_bits).unwrap_or(0) == 0
            }
            (IpAddr::V6(range), IpAddr::V6(address)) => {
                (range.to_bits() ^ address.to_bits()).checked_shr(host_bits).unwrap_or(0) == 0
            }
            _ => false,
        }
    }
}

impl fmt::Display for IpRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.address, self.prefix)
    }
}

/// Lists the ranges, with host names resolved.
impl fmt::Display for IpRangeSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, range) in self.ranges.iter().enumerate() {
            write!(f, "{}{range}", if index == 0 { "" } else { ", " })?;
        }
        Ok(())
    }
}

/// Ported from: org/cloudburstmc/netty/util/nethernet/IpRangeSetTest.java
#[cfg(test)]
mod tests {
    use super::*;

    async fn set(entries: &[&str]) -> IpRangeSet {
        IpRangeSet::parse(entries).await
    }

    fn contains(set: &IpRangeSet, address: &str) -> bool {
        set.contains(address.parse().unwrap())
    }

    #[tokio::test]
    async fn keeps_only_the_entries_it_could_parse() {
        assert_eq!(set(&[" 10.0.0.0/8 ", "not an address"]).await.to_string(), "10.0.0.0/8");
    }

    #[tokio::test]
    async fn writes_entries_as_numeric_cidr() {
        let set = set(&["2001:0db8:0:0::1", "2001:db8::/ 32", "[::1]", "::ffff:10.0.0.1"]).await;
        assert_eq!(set.to_string(), "2001:db8::1/128, 2001:db8::/32, ::1/128, 10.0.0.1/32");
    }

    #[tokio::test]
    async fn trusts_every_address_a_name_resolves_to() {
        let set = set(&["localhost"]).await;
        assert!(!set.is_empty());
        for address in lookup_host(("localhost", 0)).await.unwrap() {
            assert!(set.contains(address.ip()), "{address}");
        }
    }

    #[tokio::test]
    async fn matches_inside_an_ipv4_range() {
        let set = set(&["10.0.0.0/8"]).await;
        assert!(contains(&set, "10.0.0.1"));
        assert!(contains(&set, "10.255.255.254"));
        assert!(contains(&set, "::ffff:10.0.0.1"));
        assert!(!contains(&set, "11.0.0.1"));
        assert!(!contains(&set, "::1"));
    }

    #[tokio::test]
    async fn matches_inside_an_ipv6_range() {
        let set = set(&["2001:db8::/32"]).await;
        assert!(contains(&set, "2001:db8::1"));
        assert!(contains(&set, "2001:db8:dead:beef::5"));
        assert!(!contains(&set, "2001:db9::1"));
        assert!(!contains(&set, "10.0.0.1"));
    }

    #[tokio::test]
    async fn a_prefix_of_zero_covers_its_whole_family() {
        let set = set(&["0.0.0.0/0"]).await;
        assert!(contains(&set, "203.0.113.7"));
        assert!(!contains(&set, "2001:db8::1"));
    }

    #[tokio::test]
    async fn a_bare_address_covers_only_itself() {
        let set = set(&["192.168.1.5", "2001:db8::1"]).await;
        assert!(contains(&set, "192.168.1.5"));
        assert!(!contains(&set, "192.168.1.6"));
        assert!(contains(&set, "2001:db8::1"));
        assert!(!contains(&set, "2001:db8::2"));
    }

    #[tokio::test]
    async fn combines_entries_and_skips_broken_ones() {
        let set = set(&["10.0.0.0/8", "not an address", "192.168.1.5", ""]).await;
        assert!(contains(&set, "10.1.2.3"));
        assert!(contains(&set, "192.168.1.5"));
        assert!(!contains(&set, "172.16.0.1"));
    }

    #[tokio::test]
    async fn trusts_nothing_without_a_usable_entry() {
        assert!(set(&[]).await.is_empty());
        assert!(set(&["", "   "]).await.is_empty());
        // A file of typos must not become a wildcard
        let typos = set(&["not an address", "10.0.0.0/x", "10.0.0.0/99", "10.0.0.0/33", "2001:db8::/129"]).await;
        assert!(typos.is_empty());
        assert!(!contains(&typos, "10.0.0.1"));
    }
}
