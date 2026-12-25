//! What tests of connections share.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::UdpSocket;

/// Stands between one client and a server and holds every datagram up, so that the way there and
/// back takes at least twice the delay. Both sides know the other one by the address returned.
pub async fn slow_path(server: SocketAddr, delay: Duration) -> SocketAddr {
    let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.expect("a loopback socket"));
    let address = socket.local_addr().expect("it is bound");
    tokio::spawn(async move {
        let mut client = None;
        let mut buffer = [0; 2048];
        while let Ok((length, source)) = socket.recv_from(&mut buffer).await {
            if source != server {
                client = Some(source);
            }
            let Some(destination) = (if source == server { client } else { Some(server) }) else {
                continue;
            };
            let (socket, datagram) = (socket.clone(), buffer[..length].to_vec());
            tokio::spawn(async move {
                tokio::time::sleep(delay).await;
                let _ = socket.send_to(&datagram, destination).await;
            });
        }
    });
    address
}
