//! Binding a port for IPv4 and IPv6 at once.
//!
//! No Java counterpart: a socket of Java for a wildcard takes IPv4 and IPv6 already.

use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};

use socket2::Socket;

/// Binds the address with `bind`. A wildcard takes IPv4 and IPv6, as Java's does.
pub(super) fn dual_stack(address: SocketAddr, bind: impl Fn(SocketAddr) -> io::Result<Socket>) -> io::Result<Socket> {
    if !address.ip().is_unspecified() {
        return bind(address);
    }
    // macOS gives IPv6 a port that another program has for IPv4, and IPv4 clients then reach that program
    let ipv4 = bind((Ipv4Addr::UNSPECIFIED, address.port()).into())?;
    let port = ipv4.local_addr()?.as_socket().map_or(address.port(), |local| local.port());
    drop(ipv4);
    match bind((Ipv6Addr::UNSPECIFIED, port).into()) {
        Err(_) if address.is_ipv4() => bind(SocketAddr::new(address.ip(), port)),
        bound => bound,
    }
}
