//! Proves to a Java server in online mode who the player is
//!
//! Ported from: org/geysermc/mcprotocollib/auth/SessionService.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/auth/SessionService.java

use std::time::Duration;

use uuid::Uuid;

const JOIN_ENDPOINT: &str = "https://sessionserver.mojang.com/session/minecraft/join";

/// Tells Mojang that the player joins the server. The server asks for it, so a refusal is noticed
/// there and only an unreachable Mojang is an error.
///
/// Ported from: `SessionService.joinServer`
pub async fn join_server(access_token: &str, profile_id: Uuid, server_id: &str) -> reqwest::Result<()> {
    join(JOIN_ENDPOINT, access_token, profile_id, server_id).await
}

async fn join(endpoint: &str, access_token: &str, profile_id: Uuid, server_id: &str) -> reqwest::Result<()> {
    let body = serde_json::json!({
        "accessToken": access_token,
        "selectedProfile": profile_id.simple().to_string(),
        "serverId": server_id,
    });
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .read_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .post(endpoint)
        .header("Accept", "application/json")
        .header("Accept-Language", "en-US,en")
        .json(&body)
        .send()
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    /// Takes one request and returns its first line and its body
    async fn session_server(listener: TcpListener, status: &str) -> (String, serde_json::Value) {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut received = Vec::new();
        loop {
            assert_ne!(stream.read_buf(&mut received).await.unwrap(), 0);
            let text = String::from_utf8_lossy(&received);
            let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
            if let Ok(body) = serde_json::from_str(body) {
                let answer = format!("HTTP/1.1 {status}\r\ncontent-length: 0\r\n\r\n");
                stream.write_all(answer.as_bytes()).await.unwrap();
                return (head.lines().next().unwrap().to_owned(), body);
            }
        }
    }

    #[tokio::test]
    async fn joins_with_the_profile_and_the_hash() {
        // The status does not matter, as in Java
        for status in ["204 No Content", "403 Forbidden"] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let endpoint = format!("http://{}/session/minecraft/join", listener.local_addr().unwrap());
            let joining = join(&endpoint, "synthetic", Uuid::from_u128(0xabc), "HASH");
            let (joined, (line, body)) = tokio::join!(joining, session_server(listener, status));
            joined.unwrap();
            assert_eq!(line, "POST /session/minecraft/join HTTP/1.1");
            assert_eq!(body, serde_json::json!({
                "accessToken": "synthetic",
                "selectedProfile": "00000000000000000000000000000abc",
                "serverId": "HASH",
            }));
        }
    }

    #[tokio::test]
    async fn fails_without_an_answer() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        assert!(join(&endpoint, "synthetic", Uuid::nil(), "0").await.is_err());
    }
}
