//! How many connections one address may have over NetherNet.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/config/DefaultNetherServerThrottle.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/config/DefaultNetherServerThrottle.java

use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use rak_rs::{Throttle, Throttled};

/// Counts the connections of built-in signaling, by where the client signaled from.
pub(super) struct JoinThrottle {
    started: Instant,
    throttled: Mutex<Throttled>,
}

impl JoinThrottle {
    pub fn new(throttle: Option<Throttle>) -> Arc<Self> {
        Arc::new(Self { started: Instant::now(), throttled: Mutex::new(Throttled::new(throttle)) })
    }

    /// Counts a connection until the returned place is dropped. `None` if the address has too many already.
    pub fn enter(self: &Arc<Self>, address: IpAddr) -> Option<Place> {
        let network = network_of(address);
        let now = self.started.elapsed().as_millis() as i64;
        self.throttled().accept(network, now).then(|| Place { throttle: self.clone(), network })
    }

    fn throttled(&self) -> MutexGuard<'_, Throttled> {
        self.throttled.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One host usually has a whole /64 of IPv6.
fn network_of(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V4(_) => address,
        IpAddr::V6(address) => Ipv6Addr::from_bits(address.to_bits() & (u128::MAX << 64)).into(),
    }
}

/// One connection of an address.
pub(super) struct Place {
    throttle: Arc<JoinThrottle>,
    network: IpAddr,
}

impl Drop for Place {
    fn drop(&mut self) {
        self.throttle.throttled().closed(self.network);
    }
}

/// Ported from: org/cloudburstmc/netty/channel/nethernet/config/DefaultNetherServerThrottleTest.java
#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn throttle(max_connections: u32, window: u64, max_connects: u32) -> impl Fn(&str) -> Option<Place> {
        let window = Duration::from_millis(window);
        let throttle = JoinThrottle::new(Some(Throttle { max_connections, max_connects, window }));
        move |address| throttle.enter(address.parse().unwrap())
    }

    #[test]
    fn limits_the_joins_of_each_address_within_a_window() {
        let enter = throttle(10, 60_000, 3);
        for _ in 0..3 {
            assert!(enter("192.0.2.1").is_some());
        }
        assert!(enter("192.0.2.1").is_none());
        assert!(enter("192.0.2.2").is_some(), "another address has a window of its own");

        let enter = throttle(10, 200, 1);
        assert!(enter("192.0.2.1").is_some());
        assert!(enter("192.0.2.1").is_none());
        std::thread::sleep(Duration::from_millis(250));
        assert!(enter("192.0.2.1").is_some());
    }

    #[test]
    fn limits_the_open_connections_of_each_address() {
        let enter = throttle(2, 60_000, 100);
        let (first, _second) = (enter("192.0.2.1").unwrap(), enter("192.0.2.1").unwrap());
        assert!(enter("192.0.2.1").is_none());
        drop(first);
        assert!(enter("192.0.2.1").is_some());
    }

    #[test]
    fn ipv6_counts_by_network() {
        let enter = throttle(10, 60_000, 1);
        assert!(enter("2001:db8::1").is_some());
        assert!(enter("2001:db8::2").is_none());
        assert!(enter("2001:db8:0:1::1").is_some());
    }

    #[test]
    fn without_a_throttle_everybody_gets_in() {
        let throttle = JoinThrottle::new(None);
        let places: Vec<_> = (0..100).map_while(|_| throttle.enter("192.0.2.1".parse().unwrap())).collect();
        assert_eq!(places.len(), 100);
    }
}
