//! The one UDP port every client's connection shares.
//!
//! A STUN request names the connection it belongs to. Everything else is told apart by its source,
//! once a request from there has passed the connection's integrity check.

use std::collections::{HashMap, HashSet};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use bytes::Bytes;
use socket2::{Domain, Protocol, Socket, Type};
use str0m::ice::StunMessage;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tracing::{debug, trace};

/// What one connection may have waiting. A full queue drops, as a full socket buffer would.
const DATAGRAM_QUEUE: usize = 1024;
/// More addresses than one client ever sends from.
const MAX_ADDRESSES_PER_PEER: usize = 64;
/// Room for the bursts of many clients at once. The system may grant less.
const SOCKET_BUFFER: usize = 4 * 1024 * 1024;

pub(super) struct Datagram {
    pub source: SocketAddr,
    pub contents: Bytes,
}

pub(super) struct UdpMux {
    socket: UdpSocket,
    port: u16,
    /// The bound address, or `None` for every interface.
    bound: Option<IpAddr>,
    /// Whether the socket is IPv6, which then carries IPv4 as mapped addresses.
    ipv6: bool,
    routes: Mutex<Routes>,
}

#[derive(Default)]
struct Routes {
    /// By the ICE user name fragment this side chose.
    peers: HashMap<Arc<str>, mpsc::Sender<Datagram>>,
    /// Where a connection's own traffic comes from. The latest to prove itself wins.
    authenticated: HashMap<SocketAddr, Arc<str>>,
    /// Where connections sent checks to, so that the responses find their way back.
    checked: HashMap<SocketAddr, Vec<Arc<str>>>,
}

impl UdpMux {
    /// Binds the port. A wildcard address takes IPv4 and IPv6, as Java's does.
    pub fn bind(address: SocketAddr) -> io::Result<Arc<Self>> {
        let socket = match address {
            SocketAddr::V4(v4) if v4.ip().is_unspecified() => {
                bind_socket((Ipv6Addr::UNSPECIFIED, address.port()).into())
                    .or_else(|_| bind_socket(address))?
            }
            _ => bind_socket(address)?,
        };
        let socket = UdpSocket::from_std(socket.into())?;
        let local = socket.local_addr()?;
        Ok(Arc::new(Self {
            port: local.port(),
            bound: (!address.ip().is_unspecified()).then_some(address.ip()),
            ipv6: local.is_ipv6(),
            socket,
            routes: Mutex::default(),
        }))
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The addresses of this host a client could reach the port at, IPv4 first.
    pub fn hosts(&self) -> Vec<SocketAddr> {
        let mut addresses: Vec<IpAddr> = match self.bound {
            Some(bound) => vec![bound],
            None => match if_addrs::get_if_addrs() {
                Ok(interfaces) => interfaces
                    .iter()
                    .filter(|interface| interface.is_oper_up())
                    .map(|interface| interface.ip())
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
            IpAddr::V6(address) => {
                self.ipv6 && !address.is_loopback() && !address.is_unicast_link_local()
            }
        }
    }

    /// Hands every datagram to its connection, until the task is dropped.
    pub async fn dispatch(self: Arc<Self>) {
        // No WebRTC stack sends more than an Ethernet frame holds
        let mut buffer = [0; 2048];
        loop {
            match self.socket.recv_from(&mut buffer).await {
                Ok((length, source)) => {
                    let source = SocketAddr::new(source.ip().to_canonical(), source.port());
                    self.route(source, &buffer[..length]);
                }
                Err(error) => {
                    // Such as a port unreachable from a client that left
                    trace!("Receiving on the NetherNet port failed: {error}");
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            }
        }
    }

    fn route(&self, source: SocketAddr, contents: &[u8]) {
        // RFC 7983: the first byte of STUN is 0 to 3
        let stun = match contents.first() {
            None => return,
            Some(0..=3) => match StunMessage::parse(contents) {
                Ok(message) => Some(message),
                Err(_) => return,
            },
            Some(_) => None,
        };
        let routes = self.routes();
        let deliver = |ufrag: &str| {
            if let Some(peer) = routes.peers.get(ufrag) {
                let contents = Bytes::copy_from_slice(contents);
                if peer.try_send(Datagram { source, contents }).is_err() {
                    trace!("Dropped a datagram for a connection that is behind or gone");
                }
            }
        };
        match stun {
            Some(request) if request.is_binding_request() => {
                if let Some((local, _)) = request.split_username() {
                    deliver(local);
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

    /// Sends one datagram. A failure is a lost packet, which the layers above repeat.
    pub async fn send(&self, contents: &[u8], destination: SocketAddr) {
        let destination = match destination {
            SocketAddr::V4(v4) if self.ipv6 => {
                SocketAddrV6::new(v4.ip().to_ipv6_mapped(), v4.port(), 0, 0).into()
            }
            _ => destination,
        };
        if let Err(error) = self.socket.send_to(contents, destination).await {
            trace!("Sending on the NetherNet port failed: {error}");
        }
    }

    /// Registers a connection. Its datagrams arrive until the route is dropped.
    pub fn register(self: &Arc<Self>, ufrag: &str) -> (Route, mpsc::Receiver<Datagram>) {
        let ufrag: Arc<str> = ufrag.into();
        let (sender, receiver) = mpsc::channel(DATAGRAM_QUEUE);
        self.routes().peers.insert(ufrag.clone(), sender);
        let route = Route {
            mux: self.clone(),
            ufrag,
            authenticated: HashSet::new(),
            checked: HashSet::new(),
        };
        (route, receiver)
    }

    fn routes(&self) -> MutexGuard<'_, Routes> {
        self.routes.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn bind_socket(address: SocketAddr) -> io::Result<Socket> {
    let socket = Socket::new(Domain::for_address(address), Type::DGRAM, Some(Protocol::UDP))?;
    if address.is_ipv6() {
        socket.set_only_v6(address.ip() != IpAddr::V6(Ipv6Addr::UNSPECIFIED))?;
    }
    let _ = socket.set_recv_buffer_size(SOCKET_BUFFER);
    let _ = socket.set_send_buffer_size(SOCKET_BUFFER);
    socket.set_nonblocking(true)?;
    socket.bind(&address.into())?;
    Ok(socket)
}

/// One connection's place on the shared port.
pub(super) struct Route {
    mux: Arc<UdpMux>,
    ufrag: Arc<str>,
    authenticated: HashSet<SocketAddr>,
    checked: HashSet<SocketAddr>,
}

impl Route {
    /// Takes what else arrives from an address that passed the integrity check.
    pub fn authenticated(&mut self, source: SocketAddr) {
        if self.authenticated.len() < MAX_ADDRESSES_PER_PEER && self.authenticated.insert(source) {
            self.mux.routes().authenticated.insert(source, self.ufrag.clone());
        }
    }

    pub async fn send(&mut self, contents: &[u8], destination: SocketAddr) {
        let stun = contents.first().is_some_and(|first| *first < 4);
        if stun && self.checked.len() < MAX_ADDRESSES_PER_PEER && self.checked.insert(destination) {
            self.mux.routes().checked.entry(destination).or_default().push(self.ufrag.clone());
        }
        self.mux.send(contents, destination).await;
    }
}

impl Drop for Route {
    fn drop(&mut self) {
        let mut routes = self.mux.routes();
        routes.peers.remove(&self.ufrag);
        for source in &self.authenticated {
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
pub(super) fn local_side(hosts: &[SocketAddr], port: u16) -> Vec<SocketAddr> {
    let first = |ipv4: bool| hosts.iter().find(|host| host.is_ipv4() == ipv4).copied();
    let sides: Vec<SocketAddr> = [first(true), first(false)].into_iter().flatten().collect();
    if sides.is_empty() {
        return vec![(Ipv4Addr::LOCALHOST, port).into()];
    }
    sides
}

#[cfg(test)]
mod tests {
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
        let mux = UdpMux::bind("127.0.0.1:0".parse().unwrap()).unwrap();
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

        a.authenticated(client);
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
    async fn a_wildcard_takes_ipv4_and_answers_it() {
        let mux = UdpMux::bind("0.0.0.0:0".parse().unwrap()).unwrap();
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
}
