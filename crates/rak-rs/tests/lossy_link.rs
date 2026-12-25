//! Messages have to arrive completely and in order, however many datagrams get lost.
//!
//! A single message that is lost for good stops the game of a Bedrock client, as it waits for it
//! before it reads anything that was sent later.

use std::net::SocketAddr;
use std::time::Duration;

use rak_rs::client::Client;
use rak_rs::server::Listener;
use tokio::net::UdpSocket;
use tokio::time::{sleep, timeout};

/// Forwards datagrams between one client and the server. Once a client is connected, it loses
/// about every fifth in both directions, also of those that are sent again.
async fn lossy_proxy(server: SocketAddr) -> SocketAddr {
    let outside = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let inside = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    inside.connect(server).await.unwrap();
    let address = outside.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut from_client, mut from_server) = ([0; 2048], [0; 2048]);
        let mut client = None;
        let mut random = 1u32;
        let mut seen = 0;
        loop {
            let mut lost = |datagram: &[u8]| {
                seen += 1;
                random = random.wrapping_mul(1_103_515_245).wrapping_add(12345);
                datagram[0] >= 0x80 && seen > 20 && (random >> 16) % 5 == 0
            };
            tokio::select! {
                Ok((length, sender)) = outside.recv_from(&mut from_client) => {
                    client = Some(sender);
                    if !lost(&from_client[..length]) {
                        let _ = inside.send(&from_client[..length]).await;
                    }
                }
                Ok(length) = inside.recv(&mut from_server) => {
                    if let Some(client) = client.filter(|_| !lost(&from_server[..length])) {
                        let _ = outside.send_to(&from_server[..length], client).await;
                    }
                }
            }
        }
    });
    address
}

/// Sizes of small packets, and some that need to be split.
fn message(number: u32) -> Vec<u8> {
    let length = if number % 40 == 0 { 20_000 } else { 60 + number as usize % 300 };
    let mut message = vec![0xfe; length];
    message[1..5].copy_from_slice(&number.to_le_bytes());
    message
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_message_arrives_in_order() {
    const MESSAGES: u32 = 1000;

    let port = UdpSocket::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut server = Listener::bind(address).await.unwrap();
    server.start().await.unwrap();

    let mut client = Client::new(11, 1200);
    let proxy = lossy_proxy(address).await;
    let (connected, connection) = tokio::join!(client.connect(proxy), server.accept());
    connected.unwrap();
    let connection = connection.unwrap();
    let sending = tokio::spawn(async move {
        for number in 0..MESSAGES {
            connection.send(&message(number), true).await.unwrap();
            if number % 10 == 0 {
                sleep(Duration::from_millis(2)).await;
            }
        }
        connection
    });

    for number in 0..MESSAGES {
        let received = timeout(Duration::from_secs(10), client.recv())
            .await
            .unwrap_or_else(|_| panic!("message {number} never arrived"))
            .expect("the connection stays open");
        let arrived = u32::from_le_bytes(received[1..5].try_into().unwrap());
        assert_eq!(arrived, number, "out of order");
        assert_eq!(received, message(number), "content of {number}");
    }
    sending.await.unwrap();
}
