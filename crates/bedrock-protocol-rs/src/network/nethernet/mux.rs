//! The one UDP port every client's connection shares.
//!
//! A STUN request names the connection it belongs to. Everything else is told apart by its source,
//! once a request from there has passed the connection's integrity check.
//!
//! Ported from: org/cloudburstmc/netty/util/nethernet/IceProxyProtocol.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/util/nethernet/IceProxyProtocol.java

use std::collections::{HashMap, HashSet};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use bytes::Bytes;
use rak_rs::proxy_protocol;
use socket2::{Domain, Protocol, SockRef, Socket, Type};
use str0m::ice::StunMessage;
use tokio::net::UdpSocket;
use tokio::sync::oneshot;
use tokio::time::timeout;
use tracing::{debug, trace};

use super::bind::dual_stack;
use super::stun::message;
use crate::network::IpRangeSet;

/// What one connection may have waiting. A full queue drops, as a full socket buffer would.
const DATAGRAM_QUEUE: usize = 1024;
/// More addresses than one client ever sends from.
const MAX_ADDRESSES_PER_PEER: usize = 64;
/// Room for the bursts of many clients at once. The system may grant less.
const SOCKET_BUFFER: usize = 4 * 1024 * 1024;
/// How long to wait for a STUN server after each time it is asked.
const STUN_WAITS: [Duration; 5] = [
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(4),
];

pub(in crate::network) struct Datagram {
    /// The client, also if a relay brought this.
    pub source: SocketAddr,
    /// The PROXY protocol relay that brought this.
    pub relay: Option<SocketAddr>,
    pub contents: Bytes,
}

/// Takes the first checks of connections nobody registered. Runs where every datagram is received, so
/// whatever it registers gets all that follows.
pub(in crate::network) type Unclaimed = Box<dyn Fn(Datagram) + Send + Sync>;

pub(in crate::network) struct UdpMux {
    socket: UdpSocket,
    port: u16,
    /// The bound address, or `None` for every interface.
    bound: Option<IpAddr>,
    /// Whether the socket is IPv6, which then carries IPv4 as mapped addresses.
    ipv6: bool,
    /// The PROXY protocol relays every client comes through. None if clients connect directly.
    relays: IpRangeSet,
    routes: Mutex<Routes>,
    unclaimed: OnceLock<Unclaimed>,
}

#[derive(Default)]
struct Routes {
    /// By the ICE user name fragment this side chose.
    peers: HashMap<Arc<str>, small_queue::Sender<Datagram>>,
    /// Where a connection's own traffic comes from. The latest to prove itself wins.
    authenticated: HashMap<SocketAddr, Arc<str>>,
    /// Where connections sent checks to, so that the responses find their way back.
    checked: HashMap<SocketAddr, Vec<Arc<str>>>,
    /// The STUN servers being asked for the public address of this port.
    asked: HashMap<message::Transaction, (SocketAddr, oneshot::Sender<Option<SocketAddr>>)>,
}

impl Routes {
    fn deliver(&self, ufrag: &str, datagram: Datagram) {
        if let Some(peer) = self.peers.get(ufrag) {
            if peer.try_send(datagram).is_err() {
                trace!("Dropped a datagram for a connection that is behind or gone");
            }
        }
    }
}

impl UdpMux {
    /// Binds the port. A wildcard address takes IPv4 and IPv6.
    pub fn bind(address: SocketAddr, relays: IpRangeSet) -> io::Result<Arc<Self>> {
        let socket = UdpSocket::from_std(dual_stack(address, bind_socket)?.into())?;
        let local = socket.local_addr()?;
        Ok(Arc::new(Self {
            port: local.port(),
            bound: (!address.ip().is_unspecified()).then_some(address.ip()),
            ipv6: local.is_ipv6(),
            relays,
            socket,
            routes: Mutex::default(),
            unclaimed: OnceLock::new(),
        }))
    }

    /// How many bytes the system keeps until they are read. What doesn't fit is lost, and clients send it again.
    pub fn set_receive_buffer(&self, size: usize) {
        if let Err(error) = SockRef::from(&self.socket).set_recv_buffer_size(size) {
            debug!("Could not change the buffer of the NetherNet socket: {error}");
        }
    }

    /// Hands checks that name no registered connection to this from now on. Only once.
    pub fn on_unclaimed(&self, unclaimed: Unclaimed) {
        let _ = self.unclaimed.set(unclaimed);
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Where this listens, for the operator.
    pub fn bound_to(&self) -> SocketAddr {
        let every = if self.ipv6 { Ipv6Addr::UNSPECIFIED.into() } else { Ipv4Addr::UNSPECIFIED.into() };
        SocketAddr::new(self.bound.unwrap_or(every), self.port)
    }

    /// Whether only clients on this machine can reach the port.
    pub fn is_loopback(&self) -> bool {
        self.bound.is_some_and(|bound| bound.is_loopback())
    }

    /// Whether every client comes through a PROXY protocol relay.
    pub fn is_relayed(&self) -> bool {
        !self.relays.is_empty()
    }

    /// Whether this is the port itself, port 0 standing for any.
    pub fn is_at(&self, endpoint: SocketAddr) -> bool {
        let held = |address: IpAddr| match self.bound {
            Some(bound) => bound == address,
            None => {
                address.is_loopback()
                    || if_addrs::get_if_addrs().is_ok_and(|held| held.iter().any(|interface| interface.ip() == address))
            }
        };
        (endpoint.port() == 0 || endpoint.port() == self.port) && held(endpoint.ip())
    }

    /// Whether the port takes traffic of a family.
    pub fn takes(&self, ipv6: bool) -> bool {
        match self.bound {
            Some(bound) => bound.is_ipv6() == ipv6,
            None => self.ipv6 || !ipv6,
        }
    }

    /// The addresses of this host a client could reach the port at, IPv4 first.
    pub fn hosts(&self) -> Vec<SocketAddr> {
        let mut addresses: Vec<IpAddr> = match self.bound {
            Some(bound) => vec![bound],
            None => match if_addrs::get_if_addrs() {
                Ok(interfaces) => interfaces
                    .iter()
                    .filter(|interface| interface.is_oper_up())
                    .map(if_addrs::Interface::ip)
                    .filter(|address| self.gathers(address))
                    .collect(),
                Err(error) => {
                    debug!("Could not list the network interfaces: {error}");
                    Vec::new()
                }
            },
        };
        addresses.sort_by_key(IpAddr::is_ipv6);
        let mut seen = HashSet::new();
        addresses.retain(|address| seen.insert(*address));
        addresses.into_iter().map(|address| SocketAddr::new(address, self.port)).collect()
    }

    fn gathers(&self, address: &IpAddr) -> bool {
        match address {
            IpAddr::V4(address) => !address.is_loopback() && !address.is_link_local(),
            IpAddr::V6(address) => self.ipv6 && !address.is_loopback() && !address.is_unicast_link_local(),
        }
    }

    /// Hands every datagram to its connection, until the task is dropped.
    pub async fn dispatch(self: Arc<Self>) {
        // No WebRTC stack sends more than an Ethernet frame holds, and a relay adds its header
        let mut buffer = [0; 2048];
        loop {
            match self.socket.recv_from(&mut buffer).await {
                Ok((length, source)) => {
                    let source = SocketAddr::new(source.ip().to_canonical(), source.port());
                    self.route(source, &buffer[..length]);
                }
                // Nobody sends that much, and waiting would be for everybody
                #[cfg(windows)]
                Err(error) if geyserite_windows::network::is_cut_off(&error) => {}
                Err(error) => {
                    // Such as a port unreachable from a client that left
                    trace!("Receiving on the NetherNet port failed: {error}");
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            }
        }
    }

    fn route(&self, sender: SocketAddr, contents: &[u8]) {
        let (source, relay, contents) = if self.is_relayed() {
            let Some((client, contents)) = self.unwrap_relayed(sender, contents) else {
                return;
            };
            (client, Some(sender), contents)
        } else {
            (sender, None, contents)
        };
        // RFC 7983: the first byte of STUN is 0 to 3
        let stun = match contents.first() {
            None => return,
            Some(0..=3) if self.route_mapped_address(source, contents) => return,
            Some(0..=3) => match StunMessage::parse(contents) {
                Ok(message) => Some(message),
                Err(_) => return,
            },
            Some(_) => None,
        };
        let routes = self.routes();
        let datagram = || Datagram { source, relay, contents: Bytes::copy_from_slice(contents) };
        let deliver = |ufrag: &str| routes.deliver(ufrag, datagram());
        match stun {
            Some(request) if request.is_binding_request() => {
                if let Some((local, _)) = request.split_username() {
                    if routes.peers.contains_key(local) {
                        deliver(local);
                    } else if let Some(unclaimed) = self.unclaimed.get() {
                        drop(routes);
                        unclaimed(datagram());
                    }
                }
            }
            Some(_) => {
                // Only the connection that sent the check knows its transaction
                for ufrag in routes.checked.get(&source).into_iter().flatten() {
                    deliver(ufrag);
                }
            }
            None => {
                if let Some(ufrag) = routes.authenticated.get(&source) {
                    deliver(ufrag);
                }
            }
        }
    }

    /// The client a relay speaks for, and what it sent. Everything else is dropped behind relays.
    fn unwrap_relayed<'a>(&self, sender: SocketAddr, contents: &'a [u8]) -> Option<(SocketAddr, &'a [u8])> {
        if !self.relays.contains(sender.ip()) {
            return None;
        }
        let header = proxy_protocol::decode(contents).ok()?;
        let client = header.source?;
        Some((SocketAddr::new(client.ip().to_canonical(), client.port()), &contents[header.length..]))
    }

    /// Asks a STUN server what this port looks like from there.
    pub async fn mapped_address(&self, server: SocketAddr) -> Option<SocketAddr> {
        let transaction: message::Transaction = rand::random();
        let (sender, mut mapped) = oneshot::channel();
        self.routes().asked.insert(transaction, (server, sender));
        let _asking = Asking { mux: self, transaction };
        for wait in STUN_WAITS {
            self.send(&message::request(&transaction), server).await;
            if let Ok(answered) = timeout(wait, &mut mapped).await {
                return answered.ok().flatten();
            }
        }
        None
    }

    /// Whether this is an answer to [`Self::mapped_address`].
    fn route_mapped_address(&self, source: SocketAddr, contents: &[u8]) -> bool {
        let Some(transaction) = message::answered(contents) else {
            return false;
        };
        let mut routes = self.routes();
        if routes.asked.get(&transaction).is_none_or(|(server, _)| *server != source) {
            return false;
        }
        if let Some((_, answer)) = routes.asked.remove(&transaction) {
            let _ = answer.send(message::mapped(contents));
        }
        true
    }

    /// Sends one datagram. A failure is a lost packet, which the layers above repeat.
    pub async fn send(&self, contents: &[u8], destination: SocketAddr) {
        let destination = match destination {
            SocketAddr::V4(v4) if self.ipv6 => SocketAddrV6::new(v4.ip().to_ipv6_mapped(), v4.port(), 0, 0).into(),
            _ => destination,
        };
        if let Err(error) = self.socket.send_to(contents, destination).await {
            trace!("Sending on the NetherNet port failed: {error}");
        }
    }

    /// Registers a connection. Its datagrams arrive until the route is dropped.
    pub fn register(self: &Arc<Self>, ufrag: &str) -> (Route, small_queue::Receiver<Datagram>) {
        let ufrag: Arc<str> = ufrag.into();
        let (sender, receiver) = small_queue::bounded(DATAGRAM_QUEUE);
        self.routes().peers.insert(ufrag.clone(), sender);
        let route = Route { mux: self.clone(), ufrag, authenticated: HashMap::new(), checked: HashSet::new() };
        (route, receiver)
    }

    /// Whether this side of a connection is called that already.
    pub fn is_registered(&self, ufrag: &str) -> bool {
        self.routes().peers.contains_key(ufrag)
    }

    /// Hands a datagram to a connection that was not registered when it arrived.
    pub fn deliver(&self, ufrag: &str, datagram: Datagram) {
        self.routes().deliver(ufrag, datagram);
    }

    fn routes(&self) -> MutexGuard<'_, Routes> {
        self.routes.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn bind_socket(address: SocketAddr) -> io::Result<Socket> {
    let socket = Socket::new(Domain::for_address(address), Type::DGRAM, Some(Protocol::UDP))?;
    if address.is_ipv6() {
        socket.set_only_v6(address.ip() != IpAddr::V6(Ipv6Addr::UNSPECIFIED))?;
    }
    let _ = socket.set_recv_buffer_size(SOCKET_BUFFER);
    let _ = socket.set_send_buffer_size(SOCKET_BUFFER);
    #[cfg(windows)]
    geyserite_windows::network::ignore_unreachable(&socket)?;
    socket.set_nonblocking(true)?;
    socket.bind(&address.into())?;
    Ok(socket)
}

/// Forgets a question once nobody waits for the answer.
struct Asking<'a> {
    mux: &'a UdpMux,
    transaction: message::Transaction,
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.mux.routes().asked.remove(&self.transaction);
    }
}

/// One connection's place on the shared port.
pub(in crate::network) struct Route {
    mux: Arc<UdpMux>,
    ufrag: Arc<str>,
    /// Where the client sent from, and the relay that brought it.
    authenticated: HashMap<SocketAddr, Option<SocketAddr>>,
    checked: HashSet<SocketAddr>,
}

impl Route {
    /// Takes what else arrives from an address that passed the integrity check.
    pub fn authenticated(&mut self, source: SocketAddr, relay: Option<SocketAddr>) {
        if self.authenticated.len() < MAX_ADDRESSES_PER_PEER || self.authenticated.contains_key(&source) {
            self.authenticated.insert(source, relay);
            // Also if it is known, as another connection can have proven it since then
            self.mux.routes().authenticated.insert(source, self.ufrag.clone());
        }
    }

    /// The relay a client at this address came through.
    pub fn relay_of(&self, client: SocketAddr) -> Option<SocketAddr> {
        self.authenticated.get(&client).copied().flatten()
    }

    /// Whether every client comes through a relay.
    pub fn is_relayed(&self) -> bool {
        self.mux.is_relayed()
    }

    pub async fn send(&mut self, contents: &[u8], destination: SocketAddr) {
        let stun = contents.first().is_some_and(|first| *first < 4);
        if stun && self.checked.len() < MAX_ADDRESSES_PER_PEER && self.checked.insert(destination) {
            self.mux.routes().checked.entry(destination).or_default().push(self.ufrag.clone());
        }
        if !self.is_relayed() {
            self.mux.send(contents, destination).await;
        } else if let Some(relay) = self.relay_of(destination) {
            self.mux.send(contents, relay).await;
        }
    }
}

impl Drop for Route {
    fn drop(&mut self) {
        let mut routes = self.mux.routes();
        routes.peers.remove(&self.ufrag);
        for source in self.authenticated.keys() {
            if routes.authenticated.get(source) == Some(&self.ufrag) {
                routes.authenticated.remove(source);
            }
        }
        for destination in &self.checked {
            if let Some(ufrags) = routes.checked.get_mut(destination) {
                ufrags.retain(|ufrag| *ufrag != self.ufrag);
                if ufrags.is_empty() {
                    routes.checked.remove(destination);
                }
            }
        }
    }
}

/// The address a connection's own state uses for this side of each family.
///
/// Clients reach the port at any address of this host, or at one a NAT forwards, and the socket
/// does not say which. ICE only needs one that stays the same.
pub(in crate::network) fn local_side(hosts: &[SocketAddr], port: u16) -> Vec<SocketAddr> {
    let first = |ipv4: bool| hosts.iter().find(|host| host.is_ipv4() == ipv4).copied();
    let sides: Vec<SocketAddr> = [first(true), first(false)].into_iter().flatten().collect();
    if sides.is_empty() {
        return vec![(Ipv4Addr::LOCALHOST, port).into()];
    }
    sides
}

#[cfg(test)]
mod tests {
    use super::super::tests::proxy_header;
    use super::*;
    use str0m::ice::TransId;

    fn request(username: &str) -> Vec<u8> {
        let hmac = |_: &[u8], _: &[&[u8]]| [0; 20];
        let mut buffer = vec![0; 512];
        let length = StunMessage::binding_request(username, TransId::new(), true, 0, 0, false)
            .to_bytes(Some(b"password"), &mut buffer, hmac)
            .unwrap();
        buffer.truncate(length);
        buffer
    }

    #[tokio::test]
    async fn tells_connections_on_one_port_apart() {
        let mux = UdpMux::bind("127.0.0.1:0".parse().unwrap(), IpRangeSet::default()).unwrap();
        let (mut a, mut to_a) = mux.register("aaaa");
        let (_b, mut to_b) = mux.register("bbbb");
        let client: SocketAddr = "127.0.0.1:5000".parse().unwrap();
        let dtls = [22, 254, 253];

        mux.route(client, &request("aaaa:remote"));
        assert_eq!(to_a.try_recv().unwrap().source, client);
        assert!(to_b.try_recv().is_err());

        // Nobody has proven that this address is theirs
        mux.route(client, &dtls);
        assert!(to_a.try_recv().is_err() && to_b.try_recv().is_err());

        a.authenticated(client, None);
        mux.route(client, &dtls);
        assert_eq!(to_a.try_recv().unwrap().contents, dtls[..]);

        // Neither unknown names, other sources nor garbage reach anyone
        mux.route(client, &request("cccc:remote"));
        mux.route("127.0.0.1:5001".parse().unwrap(), &dtls);
        mux.route(client, &[]);
        mux.route(client, &[0, 1, 2]);
        assert!(to_a.try_recv().is_err() && to_b.try_recv().is_err());

        drop(a);
        mux.route(client, &dtls);
        mux.route(client, &request("aaaa:remote"));
        assert!(to_a.try_recv().is_err());
        let routes = mux.routes();
        assert_eq!((routes.peers.len(), routes.authenticated.len(), routes.checked.len()), (1, 0, 0));
    }

    #[tokio::test]
    async fn an_address_belongs_to_who_proved_it_last() {
        let mux = UdpMux::bind("127.0.0.1:0".parse().unwrap(), IpRangeSet::default()).unwrap();
        let (mut a, mut to_a) = mux.register("aaaa");
        let (mut b, mut to_b) = mux.register("bbbb");
        let client: SocketAddr = "127.0.0.1:5000".parse().unwrap();
        for _ in 0..2 {
            a.authenticated(client, None);
            mux.route(client, &[22]);
            assert!(to_a.try_recv().is_ok() && to_b.try_recv().is_err());
            b.authenticated(client, None);
            mux.route(client, &[22]);
            assert!(to_a.try_recv().is_err() && to_b.try_recv().is_ok());
        }
    }

    #[tokio::test]
    async fn a_port_another_program_has_for_ipv4_is_refused() {
        let other = std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
        let port = other.local_addr().unwrap().port();
        for wildcard in ["0.0.0.0", "::"] {
            let address = SocketAddr::new(wildcard.parse().unwrap(), port);
            let refused = UdpMux::bind(address, IpRangeSet::default()).err().map(|error| error.kind());
            assert_eq!(refused, Some(io::ErrorKind::AddrInUse), "{wildcard}");
        }
    }

    #[tokio::test]
    async fn a_wildcard_takes_ipv4_and_answers_it() {
        let mux = UdpMux::bind("0.0.0.0:0".parse().unwrap(), IpRangeSet::default()).unwrap();
        let (mut route, mut arriving) = mux.register("aaaa");
        tokio::spawn(mux.clone().dispatch());

        let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        client.send_to(&request("aaaa:remote"), ("127.0.0.1", mux.port())).await.unwrap();
        let datagram = arriving.recv().await.unwrap();
        assert_eq!(datagram.source, client.local_addr().unwrap(), "not an IPv4-mapped address");

        route.send(b"\x16answer", datagram.source).await;
        let mut buffer = [0; 16];
        let (length, _) = client.recv_from(&mut buffer).await.unwrap();
        assert_eq!(&buffer[..length], b"\x16answer");
    }

    fn relayed(client: &str, contents: &[u8]) -> Vec<u8> {
        [&proxy_header(client, 2), contents].concat()
    }

    /// Ported from: org/cloudburstmc/netty/util/nethernet/IceProxyProtocolTest.java
    #[tokio::test]
    async fn clients_behind_relays_are_known_by_their_own_address() {
        let relays = IpRangeSet::parse(&["127.0.0.1"]).await;
        let mux = UdpMux::bind("127.0.0.1:0".parse().unwrap(), relays).unwrap();
        let (mut route, mut arriving) = mux.register("aaaa");
        let relay = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let relay_address = relay.local_addr().unwrap();
        let client: SocketAddr = "203.0.113.7:40123".parse().unwrap();

        let check = request("aaaa:remote");
        mux.route(relay_address, &relayed("203.0.113.7:40123", &check));
        let datagram = arriving.try_recv().unwrap();
        assert_eq!((datagram.source, datagram.relay), (client, Some(relay_address)));
        assert_eq!(datagram.contents, check);

        // Answers go back to the relay, once the client has proven itself
        route.send(b"\x16early", client).await;
        route.authenticated(client, datagram.relay);
        route.send(b"\x16answer", client).await;
        let mut buffer = [0; 16];
        let (length, _) = relay.recv_from(&mut buffer).await.unwrap();
        assert_eq!(&buffer[..length], b"\x16answer");

        // Nobody gets past the relays, and they say who sent what
        mux.route("127.0.0.2:5000".parse().unwrap(), &relayed("203.0.113.7:40123", &request("aaaa:remote")));
        mux.route(relay_address, &request("aaaa:remote"));
        assert!(arriving.try_recv().is_err());
    }

    #[tokio::test]
    async fn asks_a_stun_server_from_the_shared_port() {
        let mux = UdpMux::bind("127.0.0.1:0".parse().unwrap(), IpRangeSet::default()).unwrap();
        tokio::spawn(mux.clone().dispatch());
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let address = server.local_addr().unwrap();
        let asking = tokio::spawn({
            let mux = mux.clone();
            async move { mux.mapped_address(address).await }
        });

        // Asked again when no answer comes
        let mut buffer = [0; 64];
        server.recv_from(&mut buffer).await.unwrap();
        let (length, from) = server.recv_from(&mut buffer).await.unwrap();
        assert_eq!((length, from.port()), (20, mux.port()));
        let transaction = buffer[8..20].try_into().unwrap();
        let mapped: SocketAddr = "93.184.216.34:40000".parse().unwrap();
        let answer = message::response(&transaction, mapped);

        // Anyone else could make up an answer
        let stranger = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        stranger.send_to(&message::response(&transaction, "93.184.216.1:1".parse().unwrap()), from).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        server.send_to(&answer, from).await.unwrap();
        assert_eq!(asking.await.unwrap(), Some(mapped));
        assert!(mux.routes().asked.is_empty());
    }
}
