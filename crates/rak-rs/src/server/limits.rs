//! What one address, and all of them together, may ask of the server.
//!
//! Ported from: org/cloudburstmc/netty/handler/codec/raknet/server/RakServerRateLimiter.java
//! Ported from: org/cloudburstmc/netty/channel/raknet/config/DefaultRakServerThrottle.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/handler/codec/raknet/server/RakServerRateLimiter.java

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use tracing::{info, trace, warn};

/// How long packets are counted for, in milliseconds.
const TICK: i64 = 10;
const BLOCKED_FOR: i64 = 10_000;
/// How often blocks are lifted.
const UNBLOCK_INTERVAL: i64 = 100;
/// How often at most blocked addresses are logged, as an attacker has any number of them.
const LOG_INTERVAL: i64 = 1000;

/// Drops what comes faster than the limits, and blocks who sends it.
#[derive(Debug)]
pub(super) struct RateLimiter {
    packet_limit: u32,
    global_packet_limit: u32,
    tick: i64,
    packets: HashMap<SocketAddr, u32>,
    all_packets: u32,
    blocked_until: HashMap<SocketAddr, i64>,
    next_unblock: i64,
    /// Blocked and unblocked since the last log entry
    unlogged: (usize, usize),
    next_log: i64,
}

impl RateLimiter {
    /// A limit of 0 for each address turns off both.
    pub fn new(packet_limit: u32, global_packet_limit: u32) -> Self {
        Self {
            packet_limit,
            global_packet_limit,
            tick: 0,
            packets: HashMap::new(),
            all_packets: 0,
            blocked_until: HashMap::new(),
            next_unblock: 0,
            unlogged: (0, 0),
            next_log: 0,
        }
    }

    /// Whether to handle a datagram that just arrived.
    pub fn accept(&mut self, sender: SocketAddr, now: i64) -> bool {
        if self.packet_limit == 0 {
            return true;
        }
        if self.tick != now / TICK {
            self.tick = now / TICK;
            self.packets.clear();
            self.all_packets = 0;
        }
        self.all_packets += 1;
        if self.all_packets > self.global_packet_limit {
            trace!("Dropped a datagram as the global packet limit was reached");
            return false;
        }
        if now >= self.next_unblock {
            self.next_unblock = now + UNBLOCK_INTERVAL;
            let before = self.blocked_until.len();
            self.blocked_until.retain(|_, until| *until >= now);
            self.unlogged.1 += before - self.blocked_until.len();
            self.log(now);
        }
        if self.blocked_until.contains_key(&sender) {
            return false;
        }
        let packets = self.packets.entry(sender).or_insert(0);
        *packets += 1;
        if *packets > self.packet_limit {
            self.blocked_until.insert(sender, now + BLOCKED_FOR);
            self.unlogged.0 += 1;
            self.log(now);
            return false;
        }
        true
    }

    /// Whoever embeds this decides whether the addresses may be logged.
    fn log(&mut self, now: i64) {
        if now < self.next_log || self.unlogged == (0, 0) {
            return;
        }
        self.next_log = now + LOG_INTERVAL;
        let (blocked, unblocked) = std::mem::take(&mut self.unlogged);
        if blocked > 0 {
            warn!(
                "Blocked {blocked} addresses for 10 seconds, as they reached the limit of {} packets",
                self.packet_limit
            );
        }
        if unblocked > 0 {
            info!("Unblocked {unblocked} addresses");
        }
    }
}

/// Limits the connections of one IP address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Throttle {
    /// Open connections at once.
    pub max_connections: u32,
    /// New connections within `window`.
    pub max_connects: u32,
    pub window: Duration,
}

/// The connections a [`Throttle`] counts.
#[derive(Debug)]
pub struct Throttled {
    throttle: Option<Throttle>,
    connections: HashMap<IpAddr, u32>,
    /// When the window began, and connects since
    connects: HashMap<IpAddr, (i64, u32)>,
}

impl Throttled {
    pub fn new(throttle: Option<Throttle>) -> Self {
        Self { throttle, connections: HashMap::new(), connects: HashMap::new() }
    }

    /// Whether the address may open another connection, which counts from then on. `now` is in milliseconds.
    pub fn accept(&mut self, ip: IpAddr, now: i64) -> bool {
        let Some(throttle) = self.throttle else {
            return true;
        };
        let window = throttle.window.as_millis() as i64;
        self.connects.retain(|_, (began, _)| now - *began < window);
        if self.connections.get(&ip).is_some_and(|open| *open >= throttle.max_connections) {
            return false;
        }
        let (_, connects) = self.connects.entry(ip).or_insert((now, 0));
        if *connects >= throttle.max_connects {
            return false;
        }
        *connects += 1;
        *self.connections.entry(ip).or_insert(0) += 1;
        true
    }

    /// A connection that was accepted is over.
    pub fn closed(&mut self, ip: IpAddr) {
        if let Some(open) = self.connections.get_mut(&ip) {
            *open -= 1;
            if *open == 0 {
                self.connections.remove(&ip);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(port: u16) -> SocketAddr {
        SocketAddr::from(([203, 0, 113, 7], port))
    }

    #[test]
    fn blocks_who_sends_too_fast() {
        let mut limiter = RateLimiter::new(3, 1000);
        // Counted anew every 10 ms
        for now in [0, 1, 9, 10, 11, 12] {
            assert!(limiter.accept(address(1), now), "{now}");
        }
        assert!(!limiter.accept(address(1), 13));
        assert!(limiter.accept(address(2), 13));
        assert!(!limiter.accept(address(1), 9_000));
        assert!(limiter.accept(address(1), 10_150));
    }

    #[test]
    fn limits_everyone_together_without_blocking() {
        let mut limiter = RateLimiter::new(3, 5);
        let accepted = (0..10).filter(|port| limiter.accept(address(*port), 0)).count();
        assert_eq!(accepted, 5);
        assert!(limiter.accept(address(9), 10));
    }

    #[test]
    fn can_be_turned_off() {
        let mut limiter = RateLimiter::new(0, 1);
        assert!((0..1000).all(|_| limiter.accept(address(1), 0)));
    }

    #[test]
    fn throttles_connections_and_connects() {
        let window = Duration::from_secs(4);
        let mut throttled = Throttled::new(Some(Throttle { max_connections: 4, max_connects: 3, window }));
        let (ip, other) = (address(1).ip(), IpAddr::from([198, 51, 100, 1]));
        assert!((0..3).all(|_| throttled.accept(ip, 0)));
        assert!(!throttled.accept(ip, 3_999));
        assert!(throttled.accept(other, 3_999));
        assert!(throttled.accept(ip, 4_000));
        // Four are open
        assert!(!throttled.accept(ip, 8_000));
        throttled.closed(ip);
        assert!(throttled.accept(ip, 8_000));
    }
}
