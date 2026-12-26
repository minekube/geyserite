//! `--distance 100`: every packet between the clients and the proxy takes half of these milliseconds
//!
//! A client far away has more on its way to it, and answers later. That needs memory in the proxy.

use std::collections::HashMap;

use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::time::{sleep_until, Instant};

use super::*;

/// As large as a UDP packet can be
const LARGEST: usize = 64 * 1024;

type Packets = (mpsc::UnboundedSender<(Instant, Vec<u8>)>, mpsc::UnboundedReceiver<(Instant, Vec<u8>)>);

/// Opens an address that leads to the server, and all packets take so long for both ways together
pub async fn far_from(server: SocketAddr, round_trip: Duration) -> Result<SocketAddr> {
    let here = Arc::new(UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await?);
    let address = here.local_addr()?;
    let one_way = round_trip / 2;
    tokio::spawn(async move {
        let mut clients = HashMap::new();
        let mut packet = vec![0; LARGEST];
        loop {
            // An error is about a client that is gone
            let Ok((size, client)) = here.recv_from(&mut packet).await else { continue };
            let sent = (Instant::now() + one_way, packet[..size].to_vec());
            if let Some(to_server) = clients.get(&client) {
                let _: Result<_, _> = mpsc::UnboundedSender::send(to_server, sent);
                continue;
            }
            match path(server, client, here.clone(), one_way).await {
                Ok(to_server) => {
                    let _ = to_server.send(sent);
                    clients.insert(client, to_server);
                }
                Err(error) => println!("There is no path for {client}: {error:#}"),
            }
        }
    });
    Ok(address)
}

/// The server sees another address for each client. Returns what takes the packets of the client.
async fn path(
    server: SocketAddr,
    client: SocketAddr,
    here: Arc<UdpSocket>,
    one_way: Duration,
) -> Result<mpsc::UnboundedSender<(Instant, Vec<u8>)>> {
    let there = Arc::new(UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await?);
    there.connect(server).await?;
    let (to_server, mut from_client): Packets = mpsc::unbounded_channel();
    let (to_client, mut from_server): Packets = mpsc::unbounded_channel();
    let socket = there.clone();
    tokio::spawn(async move {
        while let Some((arrives, packet)) = from_client.recv().await {
            sleep_until(arrives).await;
            let _ = socket.send(&packet).await;
        }
    });
    tokio::spawn(async move {
        while let Some((arrives, packet)) = from_server.recv().await {
            sleep_until(arrives).await;
            let _ = here.send_to(&packet, client).await;
        }
    });
    tokio::spawn(async move {
        let mut packet = vec![0; LARGEST];
        loop {
            let Ok(size) = there.recv(&mut packet).await else { continue };
            if to_client.send((Instant::now() + one_way, packet[..size].to_vec())).is_err() {
                return;
            }
        }
    });
    Ok(to_server)
}
