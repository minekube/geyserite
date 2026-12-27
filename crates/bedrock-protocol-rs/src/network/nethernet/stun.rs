//! Finds the public address of this host by asking STUN servers from the port ICE uses.
//!
//! Asking from that port shows the mapping clients can use, and asking again and again keeps it
//! open. No join waits for an answer.
//!
//! Ported from: org/cloudburstmc/netty/util/nethernet/StunObserver.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/util/nethernet/StunObserver.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/DiscoveredEndpoints.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/signaling/DiscoveredEndpoints.java

use std::net::SocketAddr;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::{Duration, Instant};

use tokio::task::JoinSet;
use tokio::time::MissedTickBehavior;
use tracing::{debug, info, warn};

use super::endpoint::{scope, HostPort, Scope};
use super::mux::UdpMux;

const DEFAULT_PORT: u16 = 3478;
/// How long a mapping is still announced after the last answer that named it.
const MAX_AGE: Duration = Duration::from_secs(5 * 60);
/// Often enough that a router keeps the mapping open.
const ASK_INTERVAL: Duration = Duration::from_secs(15);
const RETRY_DELAY: Duration = Duration::from_secs(30);
/// How long a server may stay silent before that is reported.
const FIRST_ANSWER: Duration = Duration::from_secs(30);

/// What the servers currently say, which an answer announces.
#[derive(Debug, Clone, Default)]
pub struct Discovered(Arc<RwLock<Vec<SocketAddr>>>);

impl Discovered {
    pub fn endpoints(&self) -> Vec<SocketAddr> {
        self.0.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn replace(&self, endpoints: Vec<SocketAddr>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = endpoints;
    }
}

/// The STUN servers to ask, none by default.
#[derive(Debug, Clone, Default)]
pub struct StunServers(pub(super) Vec<HostPort>);

impl StunServers {
    /// Reads `stun:host[:port]` URLs.
    pub fn parse(urls: &[String]) -> Result<Self, String> {
        servers(urls).map(Self)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Each server once.
fn servers(urls: &[String]) -> Result<Vec<HostPort>, String> {
    let mut servers = Vec::new();
    for url in urls {
        let server = url
            .trim()
            .split_at_checked("stun:".len())
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("stun:"))
            .and_then(|(_, server)| HostPort::parse(server, DEFAULT_PORT))
            .ok_or_else(|| format!("Expected a stun:host[:port] URL, got {url}"))?;
        if !servers.contains(&server) {
            servers.push(server);
        }
    }
    Ok(servers)
}

/// Asks the servers until the task is dropped.
pub(in crate::network) async fn discover(mux: Arc<UdpMux>, servers: Vec<HostPort>, discovered: Discovered) {
    let mut observers: Vec<Observer> =
        servers.into_iter().map(|server| Observer::new(server, mux.port(), Instant::now())).collect();
    let mut asking = JoinSet::new();
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            Some(Ok((index, outcome))) = asking.join_next() => {
                let observer: &mut Observer = &mut observers[index];
                observer.handle(outcome, Instant::now());
            }
        }
        let now = Instant::now();
        for (index, observer) in observers.iter_mut().enumerate() {
            for request in observer.due(now) {
                let mux = mux.clone();
                asking.spawn(async move { (index, request.answer(&mux).await) });
            }
        }
        let endpoints = with_ice_port(observers.iter().flat_map(|observer| observer.usable(now)), mux.port());
        // A server that goes quiet only matters while no other one answers
        let covered = !endpoints.is_empty();
        discovered.replace(endpoints);
        for observer in &mut observers {
            observer.report(now, covered);
        }
    }
}

/// Each mapping, and its address on the ICE port as well, for a router that moved the port on the
/// way out but forwards the ICE port itself.
fn with_ice_port(mappings: impl Iterator<Item = SocketAddr>, ice_port: u16) -> Vec<SocketAddr> {
    let mut endpoints = Vec::new();
    for mapped in mappings {
        for endpoint in [mapped, SocketAddr::new(mapped.ip(), ice_port)] {
            if !endpoints.contains(&endpoint) {
                endpoints.push(endpoint);
            }
        }
    }
    endpoints
}

#[derive(Debug, PartialEq, Eq)]
enum Request {
    LookUp(HostPort),
    Ask(SocketAddr),
}

enum Outcome {
    Resolved(Result<Vec<SocketAddr>, String>),
    /// What the server sees this host as, or `None` if it did not answer.
    Mapped(SocketAddr, Option<SocketAddr>),
}

impl Request {
    async fn answer(self, mux: &UdpMux) -> Outcome {
        match self {
            Self::LookUp(server) => {
                let found = server.look_up().await.map_err(|error| error.to_string());
                Outcome::Resolved(found.and_then(|found| {
                    if found.is_empty() {
                        Err("the name has no address".to_owned())
                    } else {
                        Ok(found)
                    }
                }))
            }
            Self::Ask(server) => Outcome::Mapped(server, mux.mapped_address(server).await),
        }
    }
}

/// One address of the server.
struct Asked {
    address: SocketAddr,
    answers: u32,
    failures: u32,
    /// When to ask next, `None` while it is being asked.
    due: Option<Instant>,
}

struct Mapping {
    server: SocketAddr,
    mapped: SocketAddr,
    answered: Instant,
}

/// What is known from one server.
struct Observer {
    server: HostPort,
    ice_port: u16,
    asked: Vec<Asked>,
    /// Whether only the one address that answers is asked, as the others cannot be reached.
    pinned: bool,
    /// When to look the server up, `None` while that runs and once it is done.
    look_up: Option<Instant>,
    opened: Instant,
    mappings: Vec<Mapping>,
    announced: Vec<SocketAddr>,
    answered: bool,
    silence_reported: bool,
    unusable_reported: bool,
    failure_reported: bool,
}

impl Observer {
    fn new(server: HostPort, ice_port: u16, now: Instant) -> Self {
        info!("Running STUN discovery through {server} on udp/{ice_port}");
        Self {
            server,
            ice_port,
            asked: Vec::new(),
            pinned: false,
            look_up: Some(now),
            opened: now,
            mappings: Vec::new(),
            announced: Vec::new(),
            answered: false,
            silence_reported: false,
            unusable_reported: false,
            failure_reported: false,
        }
    }

    /// The requests to send now. Each has to come back through [`Self::handle`].
    fn due(&mut self, now: Instant) -> Vec<Request> {
        self.mappings.retain(|mapping| now.duration_since(mapping.answered) < MAX_AGE);
        let looked_up = self.look_up.is_none() && !self.asked.is_empty();
        if looked_up && self.server.is_name() && self.mappings.is_empty() && now.duration_since(self.opened) >= MAX_AGE
        {
            debug!(
                "STUN discovery through {} found no mapping in {} s, looking it up again",
                self.server,
                MAX_AGE.as_secs()
            );
            self.asked.clear();
            self.look_up = Some(now);
        }
        let mut requests = Vec::new();
        if self.look_up.is_some_and(|due| due <= now) {
            self.look_up = None;
            requests.push(Request::LookUp(self.server.clone()));
        }
        for asked in &mut self.asked {
            if asked.due.is_some_and(|due| due <= now) {
                asked.due = None;
                requests.push(Request::Ask(asked.address));
            }
        }
        requests
    }

    fn handle(&mut self, outcome: Outcome, now: Instant) {
        match outcome {
            Outcome::Resolved(Ok(addresses)) => {
                let asked = |address| Asked { address, answers: 0, failures: 0, due: Some(now) };
                self.asked = addresses.into_iter().map(asked).collect();
                self.pinned = false;
                self.opened = now;
                self.failure_reported = false;
            }
            Outcome::Resolved(Err(error)) => {
                if self.failure_reported {
                    debug!("STUN discovery through {} failed again: {error}", self.server);
                } else {
                    warn!(
                        "STUN discovery through {} failed, retrying every {} s: {error}",
                        self.server,
                        RETRY_DELAY.as_secs()
                    );
                    self.failure_reported = true;
                }
                self.look_up = Some(now + RETRY_DELAY);
            }
            Outcome::Mapped(server, mapped) => {
                let Some(asked) = self.asked.iter_mut().find(|asked| asked.address == server) else {
                    return; // From before the name was looked up again
                };
                asked.due = Some(now + ASK_INTERVAL);
                match mapped {
                    Some(mapped) => {
                        asked.answers += 1;
                        self.mappings.retain(|mapping| mapping.server != server);
                        self.mappings.push(Mapping { server, mapped, answered: now });
                    }
                    None => {
                        debug!("STUN discovery through {} at {server} got no answer", self.server);
                        asked.failures += 1;
                    }
                }
                self.pin();
            }
        }
    }

    /// Stops asking an address there is no route to, as IPv6 often is, once another one answers.
    fn pin(&mut self) {
        let unreachable: Vec<SocketAddr> = self
            .asked
            .iter()
            .filter(|asked| asked.answers == 0 && asked.failures > 0)
            .map(|asked| asked.address)
            .collect();
        let Some(answering) = self.asked.iter().position(|asked| asked.answers > 0) else {
            return;
        };
        if self.pinned || unreachable.is_empty() || !self.server.is_name() {
            return;
        }
        let answering = self.asked.swap_remove(answering);
        info!(
            "STUN discovery through {} cannot reach {} from here, asking {} only",
            self.server,
            listed(&unreachable),
            answering.address
        );
        self.mappings.retain(|mapping| mapping.server == answering.address);
        self.asked = vec![answering];
        self.pinned = true;
    }

    /// The fresh mappings clients elsewhere can reach.
    fn usable(&self, now: Instant) -> Vec<SocketAddr> {
        self.fresh(now).into_iter().filter(|mapped| scope(mapped.ip()) == Scope::Public).collect()
    }

    fn fresh(&self, now: Instant) -> Vec<SocketAddr> {
        let mut fresh = Vec::new();
        for mapping in &self.mappings {
            if now.duration_since(mapping.answered) < MAX_AGE && !fresh.contains(&mapping.mapped) {
                fresh.push(mapping.mapped);
            }
        }
        fresh
    }

    /// Logs what changed. `covered` says that some server gives this host a public address, which
    /// makes a silent one no reason to worry.
    fn report(&mut self, now: Instant, covered: bool) {
        let server = &self.server;
        let warn_unless_covered = |message: String| if covered { debug!("{message}") } else { warn!("{message}") };
        let mut usable = self.usable(now);
        usable.sort();
        if usable != self.announced {
            if usable.is_empty() {
                warn_unless_covered(format!("STUN discovery through {server} has no current mapping anymore"));
            } else {
                let moved = usable.iter().any(|endpoint| endpoint.port() != self.ice_port);
                let moved =
                    if moved { format!(", a different port than udp/{}", self.ice_port) } else { String::new() };
                info!("STUN discovery through {server} maps this host to {}{moved}", listed(&usable));
            }
            self.announced = usable;
        }
        let fresh = self.fresh(now);
        if !fresh.is_empty() {
            self.answered = true;
            if self.announced.is_empty() && !self.unusable_reported {
                warn!(
                    "STUN discovery through {server} maps this host to {}, which players elsewhere cannot reach, so it is \
                     not announced",
                    listed(&fresh)
                );
                self.unusable_reported = true;
            }
        } else if !self.answered && !self.silence_reported && now.duration_since(self.opened) >= FIRST_ANSWER {
            if !self.failure_reported {
                warn_unless_covered(format!("STUN discovery has had no answer from {server} yet"));
            }
            self.silence_reported = true;
        }
    }
}

fn listed(endpoints: &[SocketAddr]) -> String {
    let endpoints: Vec<String> = endpoints.iter().map(SocketAddr::to_string).collect();
    endpoints.join(", ")
}

/// The messages, as far as asking for a mapping takes. str0m only reads those that carry credentials,
/// which public servers have none for.
pub(super) mod message {
    use std::net::{IpAddr, Ipv6Addr, SocketAddr};

    const COOKIE: [u8; 4] = [0x21, 0x12, 0xA4, 0x42];
    const HEADER: usize = 20;
    const BINDING_SUCCESS: [u8; 2] = [0x01, 0x01];
    const BINDING_ERROR: [u8; 2] = [0x01, 0x11];
    const MAPPED_ADDRESS: u16 = 0x0001;
    const XOR_MAPPED_ADDRESS: u16 = 0x0020;

    pub type Transaction = [u8; 12];

    pub fn request(transaction: &Transaction) -> [u8; HEADER] {
        let mut request = [0; HEADER];
        request[1] = 1;
        request[4..8].copy_from_slice(&COOKIE);
        request[8..].copy_from_slice(transaction);
        request
    }

    /// The transaction a response belongs to, or `None` if this is not a response.
    pub fn answered(message: &[u8]) -> Option<Transaction> {
        let response = message.starts_with(&BINDING_SUCCESS) || message.starts_with(&BINDING_ERROR);
        let length = usize::from(u16::from_be_bytes([*message.get(2)?, *message.get(3)?]));
        (response && message.len() == HEADER + length && message[4..8] == COOKIE)
            .then(|| message[8..HEADER].try_into().ok())?
    }

    /// The address a response names.
    pub fn mapped(message: &[u8]) -> Option<SocketAddr> {
        if !message.starts_with(&BINDING_SUCCESS) {
            return None;
        }
        let mut plain = None;
        let mut attributes = message.get(HEADER..)?;
        while let [k0, k1, l0, l1, rest @ ..] = attributes {
            let length = usize::from(u16::from_be_bytes([*l0, *l1]));
            let value = rest.get(..length)?;
            match u16::from_be_bytes([*k0, *k1]) {
                XOR_MAPPED_ADDRESS => return address(value, &message[4..HEADER]),
                MAPPED_ADDRESS => plain = address(value, &[0; 16]),
                _ => {}
            }
            attributes = rest.get(length.next_multiple_of(4)..).unwrap_or_default();
        }
        plain
    }

    fn address(value: &[u8], mask: &[u8]) -> Option<SocketAddr> {
        let [_, family, port @ ..] = value else {
            return None;
        };
        let unmasked = |bytes: &[u8]| -> Vec<u8> { bytes.iter().zip(mask).map(|(byte, mask)| byte ^ mask).collect() };
        let ip: IpAddr = match family {
            1 => <[u8; 4]>::try_from(unmasked(port.get(2..6)?)).ok()?.into(),
            2 => Ipv6Addr::from(<[u8; 16]>::try_from(unmasked(port.get(2..18)?)).ok()?).to_canonical(),
            _ => return None,
        };
        let port = u16::from_be_bytes(unmasked(port.get(..2)?).try_into().ok()?);
        (port != 0).then(|| SocketAddr::new(ip, port))
    }

    #[cfg(test)]
    pub fn response(transaction: &Transaction, mapped: SocketAddr) -> Vec<u8> {
        let mut mask = COOKIE.to_vec();
        mask.extend(transaction);
        let (family, ip) = match mapped.ip() {
            IpAddr::V4(ip) => (1, ip.octets().to_vec()),
            IpAddr::V6(ip) => (2, ip.octets().to_vec()),
        };
        let masked = |bytes: &[u8]| -> Vec<u8> { bytes.iter().zip(&mask).map(|(byte, mask)| byte ^ mask).collect() };
        let mut attribute = vec![0, 0x20, 0, 4 + ip.len() as u8, 0, family];
        attribute.extend(masked(&mapped.port().to_be_bytes()));
        attribute.extend(masked(&ip));
        let mut response = BINDING_SUCCESS.to_vec();
        response.extend((attribute.len() as u16).to_be_bytes());
        response.extend(COOKIE);
        response.extend(transaction);
        response.extend(attribute);
        response
    }
}

/// Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/DiscoveredEndpointsTest.java
#[cfg(test)]
mod tests {
    use super::*;

    const ICE_PORT: u16 = 19132;

    fn address(value: &str) -> SocketAddr {
        value.parse().unwrap()
    }

    fn observer(server: &str, now: Instant) -> Observer {
        Observer::new(servers(&[format!("stun:{server}")]).unwrap().remove(0), ICE_PORT, now)
    }

    /// An observer whose server has these addresses, all of which are asked.
    fn resolved(server: &str, addresses: &[&str], now: Instant) -> Observer {
        let mut observer = observer(server, now);
        assert_eq!(observer.due(now), [Request::LookUp(observer.server.clone())]);
        observer.handle(Outcome::Resolved(Ok(addresses.iter().map(|value| address(value)).collect())), now);
        assert_eq!(observer.due(now), addresses.iter().map(|value| Request::Ask(address(value))).collect::<Vec<_>>());
        observer
    }

    fn answer(observer: &mut Observer, server: &str, mapped: Option<&str>, now: Instant) {
        observer.handle(Outcome::Mapped(address(server), mapped.map(address)), now);
    }

    #[test]
    fn reads_stun_urls_only() {
        let read = |url: &str| servers(&[url.to_owned()]).map(|servers| servers[0].to_string());
        assert_eq!(read("stun:stun.example.com").unwrap(), "stun.example.com:3478");
        assert_eq!(read(" STUN:stun.example.com:19302 ").unwrap(), "stun.example.com:19302");
        assert_eq!(read("stun:[2001:db8::1]:3479").unwrap(), "[2001:db8::1]:3479");
        for refused in
            ["", "stun:", "stun.example.com", "turn:a.example.com", "stuns:a.example.com", "stun:a:0", "stun:a?b"]
        {
            assert!(read(refused).unwrap_err().ends_with(refused), "{refused}");
        }
        let twice = ["stun:a.example.com".to_owned(), "stun:a.example.com:3478".to_owned()];
        assert_eq!(servers(&twice).unwrap().len(), 1);
    }

    #[test]
    fn announces_a_mapping_until_it_is_too_old() {
        let start = Instant::now();
        let mut observer = resolved("93.184.216.1:3478", &["93.184.216.1:3478"], start);
        assert!(observer.usable(start).is_empty());
        answer(&mut observer, "93.184.216.1:3478", Some("93.184.216.34:19132"), start);
        assert_eq!(observer.usable(start), [address("93.184.216.34:19132")]);

        // Asked again on time, and another answer replaces the first
        assert!(observer.due(start + ASK_INTERVAL.saturating_sub(Duration::from_secs(1))).is_empty());
        let again = start + ASK_INTERVAL;
        assert_eq!(observer.due(again), [Request::Ask(address("93.184.216.1:3478"))]);
        assert!(observer.due(again).is_empty(), "one at a time");
        answer(&mut observer, "93.184.216.1:3478", Some("93.184.216.35:19132"), again);
        assert_eq!(observer.usable(again), [address("93.184.216.35:19132")]);

        // Silence takes nothing back before its time
        let silent = again + ASK_INTERVAL;
        answer(&mut observer, "93.184.216.1:3478", None, silent);
        assert_eq!(observer.usable(again + MAX_AGE.saturating_sub(Duration::from_secs(1))).len(), 1);
        assert!(observer.usable(again + MAX_AGE).is_empty());
    }

    #[test]
    fn a_moved_port_comes_with_the_ice_port() {
        let mapped = ["93.184.216.34:40000", "93.184.216.34:19132", "[2606:4700::1]:19132"].map(address);
        assert_eq!(
            with_ice_port(mapped.into_iter(), ICE_PORT),
            [address("93.184.216.34:40000"), address("93.184.216.34:19132"), address("[2606:4700::1]:19132")]
        );
    }

    #[test]
    fn an_address_nobody_elsewhere_reaches_is_not_announced() {
        let now = Instant::now();
        let mut observer = resolved("93.184.216.1:3478", &["93.184.216.1:3478"], now);
        for private in ["192.168.1.5:19132", "100.64.0.1:19132", "127.0.0.1:19132", "203.0.113.1:19132"] {
            answer(&mut observer, "93.184.216.1:3478", Some(private), now);
            assert_eq!(observer.fresh(now), [address(private)]);
            assert!(observer.usable(now).is_empty(), "{private}");
        }
        observer.report(now, false);
        assert!(observer.unusable_reported);
    }

    #[test]
    fn keeps_to_the_address_that_answers() {
        let now = Instant::now();
        let (v6, v4) = ("[2606:4700::1]:3478", "93.184.216.1:3478");
        let mut observer = resolved("stun.example.com", &[v6, v4], now);
        answer(&mut observer, v4, Some("93.184.216.34:19132"), now);
        assert_eq!(observer.asked.len(), 2, "the other one may still answer");
        answer(&mut observer, v6, None, now);
        assert_eq!(observer.due(now + ASK_INTERVAL), [Request::Ask(address(v4))]);
        assert_eq!(observer.usable(now), [address("93.184.216.34:19132")]);
        // An answer that was still on its way counts for nothing
        answer(&mut observer, v6, Some("[2606:4700::2]:19132"), now);
        assert_eq!(observer.usable(now).len(), 1);
    }

    #[test]
    fn looks_a_name_up_again_when_nothing_answers() {
        let start = Instant::now();
        let mut observer = resolved("stun.example.com", &["93.184.216.1:3478"], start);
        answer(&mut observer, "93.184.216.1:3478", None, start);
        let late = start + MAX_AGE;
        assert_eq!(observer.due(late), [Request::LookUp(observer.server.clone())]);
        observer.handle(Outcome::Resolved(Ok(vec![address("93.184.216.2:3478")])), late);
        assert_eq!(observer.due(late), [Request::Ask(address("93.184.216.2:3478"))]);

        // An address has nothing to look up
        let mut observer = resolved("93.184.216.1", &["93.184.216.1:3478"], start);
        assert!(observer.due(late).is_empty());
    }

    #[test]
    fn retries_a_name_that_does_not_resolve() {
        let start = Instant::now();
        let mut observer = observer("stun.example.com", start);
        for attempt in 0..3 {
            let now = start + RETRY_DELAY * attempt;
            assert_eq!(observer.due(now), [Request::LookUp(observer.server.clone())]);
            observer.handle(Outcome::Resolved(Err("no such host".to_owned())), now);
            assert!(observer.due(now + RETRY_DELAY.saturating_sub(Duration::from_secs(1))).is_empty());
        }
    }

    #[test]
    fn reads_what_servers_answer() {
        let transaction = [7; 12];
        for mapped in ["93.184.216.34:40000", "[2606:4700::1]:19132"] {
            let response = message::response(&transaction, address(mapped));
            assert_eq!(message::answered(&response), Some(transaction));
            assert_eq!(message::mapped(&response), Some(address(mapped)));
            for length in 0..response.len() {
                assert_eq!(message::answered(&response[..length]), None);
                let _ = message::mapped(&response[..length]);
            }
        }
        // An old server that knows no masked address, behind an attribute to skip
        let mut old = vec![1, 1, 0, 20, 0x21, 0x12, 0xA4, 0x42];
        old.extend(transaction);
        old.extend([0x80, 0x22, 0, 1, b'a', 0, 0, 0]);
        old.extend([0, 1, 0, 8, 0, 1, 0x4A, 0xBC, 93, 184, 216, 34]);
        assert_eq!(message::mapped(&old), Some(address("93.184.216.34:19132")));
        assert_eq!(message::answered(&message::request(&transaction)), None);
    }
}
