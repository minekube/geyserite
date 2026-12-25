//! Asks the Geyserite that runs on this machine whether it takes players, as containers want to know.
//!
//! No Java counterpart: Geyser has no such command.

use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use anyhow::{bail, Context};
use geyserite_api::SignalingMode;

use super::nethernet_server::SIGNALING_PORT;
use super::server::own_port;
use crate::config::GeyserConfig;

const PATIENCE: Duration = Duration::from_secs(4);

/// Fails unless signaling answers a ping as it would answer the game. Nobody on this machine can ask
/// external signaling, so then it is enough that the port of NetherNet is in use.
pub async fn check(config: &GeyserConfig) -> anyhow::Result<()> {
    let mut bedrock = config.bedrock.socket_address()?;
    if config.bedrock.signaling.mode == SignalingMode::Nxs {
        if config.bedrock.webrtc_port != 0 {
            bedrock.set_port(config.bedrock.webrtc_port);
        }
        return check_in_use(bedrock);
    }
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

fn check_in_use(address: SocketAddr) -> anyhow::Result<()> {
    match UdpSocket::bind(address) {
        Err(error) if error.kind() == ErrorKind::AddrInUse => Ok(()),
        Err(error) => Err(error).with_context(|| format!("Nobody can listen on {address}")),
        Ok(_) => bail!("Geyserite takes no players, UDP port {} is not in use", address.port()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn external_signaling_needs_the_port_of_nethernet() {
        let taken = UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut config = GeyserConfig::default();
        config.bedrock.address = "127.0.0.1".into();
        config.bedrock.signaling.mode = SignalingMode::Nxs;
        config.bedrock.webrtc_port = taken.local_addr().unwrap().port();
        check(&config).await.unwrap();
        drop(taken);
        assert!(check(&config).await.is_err());
    }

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
