//! Which proxies may say where a client comes from.
//!
//! Ported from: org/cloudburstmc/netty/util/nethernet/TrustedProxies.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/util/nethernet/TrustedProxies.java

use std::time::Duration;

use bedrock_protocol_rs::network::IpRangeSet;
use reqwest::redirect;
use tracing::{error, warn};

/// Turns fetching off with "false", so that no remote server decides who is trusted.
const FETCH: &str = "GEYSER_TRUSTED_PROXIES_FETCH";
const TIMEOUT: Duration = Duration::from_secs(10);

/// Reads addresses, CIDR ranges, host names and URLs of lists of these. Empty if there is nothing usable.
pub(super) async fn parse(entries: &[String]) -> IpRangeSet {
    let fetch = std::env::var(FETCH).map_or(true, |value| !value.eq_ignore_ascii_case("false"));
    IpRangeSet::parse(&expand(entries, fetch).await).await
}

async fn expand(entries: &[String], may_fetch: bool) -> Vec<String> {
    let mut expanded = Vec::new();
    for entry in entries.iter().map(|entry| entry.trim()).filter(|entry| !entry.is_empty()) {
        if !entry.starts_with("http://") && !entry.starts_with("https://") {
            expanded.push(entry.to_owned());
        } else if !may_fetch {
            warn!("Not fetching the trusted proxy list at {entry}, {FETCH} is false, no addresses taken from it");
        } else {
            match fetch(entry).await {
                Ok(list) => expanded.extend(
                    list.lines()
                        .map(str::trim)
                        .filter(|line| !line.is_empty() && !line.starts_with('#'))
                        .map(str::to_owned),
                ),
                // A list that cannot be fetched must not widen trust, so it contributes nothing
                Err(error) => {
                    error!("Could not fetch the trusted proxy list at {entry}, no addresses taken from it: {error:#}");
                }
            }
        }
    }
    expanded
}

async fn fetch(url: &str) -> anyhow::Result<String> {
    let client = reqwest::Client::builder().timeout(TIMEOUT).redirect(redirect::Policy::none()).build()?;
    let response = client.get(url).send().await?;
    if response.status() != reqwest::StatusCode::OK {
        anyhow::bail!("returned HTTP {}", response.status());
    }
    Ok(response.text().await?)
}

/// Ported from: org/cloudburstmc/netty/util/nethernet/TrustedProxiesTest.java
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Serves this for every request and counts them.
    async fn serve(status: &str, body: &str) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/list", listener.local_addr().unwrap());
        let response =
            format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let fetches = Arc::new(AtomicUsize::new(0));
        let counter = fetches.clone();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = [0; 1024];
                let _ = stream.read(&mut request).await.unwrap();
                counter.fetch_add(1, Ordering::Relaxed);
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });
        (url, fetches)
    }

    fn list(entries: &[&str]) -> Vec<String> {
        entries.iter().map(ToString::to_string).collect()
    }

    #[tokio::test]
    async fn reads_one_address_per_line_from_a_url_each_time() {
        let (url, fetches) = serve("200 OK", "198.51.100.7\n# a comment\n\n203.0.113.0/24\n").await;
        let entries = list(&["192.0.2.1", &url]);
        assert_eq!(expand(&entries, true).await, ["192.0.2.1", "198.51.100.7", "203.0.113.0/24"]);
        let trusted = parse(&entries).await;
        for (address, listed) in
            [("192.0.2.1", true), ("198.51.100.7", true), ("203.0.113.9", true), ("198.51.100.8", false)]
        {
            assert_eq!(trusted.contains(address.parse().unwrap()), listed, "{address}");
        }
        assert_eq!(fetches.load(Ordering::Relaxed), 2);
    }

    #[tokio::test]
    async fn trusts_nobody_else_when_a_list_cannot_be_fetched() {
        let (error, _) = serve("503 Service Unavailable", "198.51.100.7").await;
        let (target, target_fetches) = serve("200 OK", "198.51.100.7").await;
        let (redirect, _) = serve(&format!("302 Found\r\nLocation: {target}"), "").await;
        for url in [&error, &redirect, "http://127.0.0.1:1/list", "https://127.0.0.1:1/list"] {
            assert_eq!(expand(&list(&["192.0.2.1", url]), true).await, ["192.0.2.1"], "{url}");
        }
        assert_eq!(target_fetches.load(Ordering::Relaxed), 0);
    }

    #[tokio::test]
    async fn fetches_nothing_when_that_is_turned_off() {
        let (url, fetches) = serve("200 OK", "198.51.100.7").await;
        let entries = list(&["192.0.2.1", "", "  ", " 10.0.0.0/8 ", &url]);
        assert_eq!(expand(&entries, false).await, ["192.0.2.1", "10.0.0.0/8"]);
        assert_eq!(fetches.load(Ordering::Relaxed), 0);
    }
}
