//! Sends every batch back, for the interop client in `e2e/nethernet-interop`.
//!
//! ```sh
//! cargo run --release -p bedrock-protocol-rs --example nethernet_echo -- 0.0.0.0:19140
//! ```

#![expect(clippy::print_stdout, reason = "it is an example")]

use std::sync::Arc;

use bedrock_protocol_rs::network::nethernet::{
    AnyToken, NetherNetConfig, NetherNetListener, OperatorIdentity, ResponseHeaders, ServerStatus, StunServers,
};
use bedrock_protocol_rs::network::IpRangeSet;
use bytes::Bytes;

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address = std::env::args().nth(1).unwrap_or("0.0.0.0:19140".to_owned()).parse()?;
    let mut listener = NetherNetListener::bind(NetherNetConfig {
        signaling_address: address,
        webrtc_address: address,
        advertised_addresses: std::env::args().skip(2).collect(),
        stun_servers: StunServers::default(),
        https: None,
        response_headers: ResponseHeaders::default(),
        forwarded_for_proxies: IpRangeSet::default(),
        proxy_protocol_proxies: IpRangeSet::default(),
        media_relays: IpRangeSet::default(),
        prefer_proxied_address: false,
        throttle: None,
        on_join_throttled: Box::new(|_| {}),
        log_addresses: Box::new(|| true),
        identity: OperatorIdentity::generate("Geyser-Echo"),
        trust: Arc::new(AnyToken),
        status: Box::new(|_| ServerStatus {
            motd: "Echo".to_owned(),
            sub_motd: "Echo".to_owned(),
            protocol: 2169,
            version: "1.26.60".to_owned(),
            players: 0,
            max_players: 1,
            self_signed_auth: true,
        }),
        on_join_failed: Box::new(|failure| println!("{}", failure.message("A player"))),
    })
    .await?;
    println!("echo on {}", listener.signaling_address());
    loop {
        let connection = listener.accept().await?;
        println!("connected {}", connection.address());
        tokio::spawn(async move {
            while let Ok(packets) = connection.recv_raw().await {
                if packets == ["close"] {
                    // Closed right behind a large message, none of which may get lost
                    let _ = connection.send_raw(Bytes::from(vec![7; 500_000])).await;
                    connection.close().await;
                    break;
                }
                if connection.send_raw_batch(&packets).await.is_err() {
                    break;
                }
            }
            println!("ended {:?}", connection.disconnect_reason());
        });
    }
}
