//! Asks the Geyserite that runs on this machine whether it takes players, as containers want to know.

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use anyhow::Context;

use super::nethernet_server::SIGNALING_PORT;
use super::server::own_port;
use crate::config::GeyserConfig;

const PATIENCE: Duration = Duration::from_secs(4);

/// Fails unless signaling answers a ping as it would answer the game.
pub async fn check(config: &GeyserConfig) -> anyhow::Result<()> {
    let bedrock = config.bedrock.socket_address()?;
    check_signaling(own_port(bedrock, SIGNALING_PORT, |name| std::env::var(name).ok())).await
}

async fn check_signaling(mut address: SocketAddr) -> anyhow::Result<()> {
    if address.ip().is_unspecified() {
        address.set_ip(Ipv4Addr::LOCALHOST.into());
    }
    let client = reqwest::Client::builder().no_proxy().timeout(PATIENCE).build()?;
    let answer = client.get(format!("http://{address}/v1/join")).send().await;
    answer.and_then(reqwest::Response::error_for_status).context("Geyserite takes no players")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn only_a_status_is_healthy() {
        for (answer, healthy) in [
            ("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}", true),
            ("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n", false),
            ("", false),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = SocketAddr::from(([0, 0, 0, 0], listener.local_addr().unwrap().port()));
            let (checked, ()) = tokio::join!(check_signaling(address), async {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = [0; 1024];
                let length = stream.read(&mut request).await.unwrap();
                assert!(request[..length].starts_with(b"GET /v1/join HTTP/1.1\r\n"));
                stream.write_all(answer.as_bytes()).await.unwrap();
            });
            assert_eq!(checked.is_ok(), healthy, "{answer:?}: {checked:?}");
        }
    }
}
