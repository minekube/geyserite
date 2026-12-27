//! Tells Mojang's session server that a player joins a Java server
//!
//! Ported from: org/geysermc/mcprotocollib/auth/SessionService.java
//! Ported from: org/geysermc/mcprotocollib/auth/util/HTTPUtils.java

use std::fmt;
use std::time::Duration;

use uuid::Uuid;

const JOIN_ENDPOINT: &str = "https://sessionserver.mojang.com/session/minecraft/join";

/// The Java account that a player uses on servers which check accounts
#[derive(Clone)]
pub struct JavaAccount {
    pub profile_id: Uuid,
    pub access_token: String,
}

impl fmt::Debug for JavaAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JavaAccount(redacted)")
    }
}

pub struct SessionService {
    join_endpoint: String,
}

impl Default for SessionService {
    fn default() -> Self {
        Self::with_join_endpoint(JOIN_ENDPOINT.to_string())
    }
}

impl SessionService {
    pub(crate) fn with_join_endpoint(join_endpoint: String) -> Self {
        Self { join_endpoint }
    }

    /// Only fails without an answer. The Java server asks the session server itself, so it is the
    /// one that rejects a player who could not join.
    pub async fn join_server(&self, account: &JavaAccount, server_id: &str) -> reqwest::Result<()> {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .read_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        let response = client
            .post(&self.join_endpoint)
            .header(reqwest::header::ACCEPT, "application/json")
            .header(reqwest::header::ACCEPT_LANGUAGE, "en-US,en")
            .json(&serde_json::json!({
                "accessToken": account.access_token,
                "selectedProfile": account.profile_id.simple().to_string(),
                "serverId": server_id,
            }))
            .send()
            .await?;
        if !response.status().is_success() {
            tracing::warn!("The session server answered the join with {}", response.status());
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    use super::*;

    /// A session server that takes one request and returns its first line and its body
    pub(crate) async fn session_server(
        status: &'static str,
    ) -> (SessionService, JoinHandle<(String, serde_json::Value)>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}/session/minecraft/join", listener.local_addr().unwrap());
        let request = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut received = Vec::new();
            loop {
                assert_ne!(stream.read_buf(&mut received).await.unwrap(), 0);
                let text = String::from_utf8_lossy(&received).to_string();
                let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                if let Ok(body) = serde_json::from_str(body) {
                    let answer = format!("HTTP/1.1 {status}\r\ncontent-length: 0\r\n\r\n");
                    stream.write_all(answer.as_bytes()).await.unwrap();
                    return (head.lines().next().unwrap().to_string(), body);
                }
            }
        });
        (SessionService::with_join_endpoint(endpoint), request)
    }

    pub(crate) fn account() -> JavaAccount {
        JavaAccount { profile_id: Uuid::from_u128(0xabc), access_token: "synthetic".to_string() }
    }

    #[tokio::test]
    async fn joins_with_the_profile_and_the_hash() {
        // The status does not matter, as in Java
        for status in ["204 No Content", "403 Forbidden"] {
            let (service, request) = session_server(status).await;
            service.join_server(&account(), "-7c9d5b").await.unwrap();
            let (line, body) = request.await.unwrap();
            assert_eq!(line, "POST /session/minecraft/join HTTP/1.1");
            assert_eq!(
                body,
                serde_json::json!({
                    "accessToken": "synthetic",
                    "selectedProfile": "00000000000000000000000000000abc",
                    "serverId": "-7c9d5b",
                })
            );
        }
    }

    #[tokio::test]
    async fn fails_without_an_answer() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let service = SessionService::with_join_endpoint(endpoint);
        assert!(service.join_server(&account(), "0").await.is_err());
        assert_eq!(format!("{:?}", account()), "JavaAccount(redacted)");
    }
}
