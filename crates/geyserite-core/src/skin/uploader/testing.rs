//! A Global API on this machine, so that tests never use the real one

use std::sync::Arc;
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use geyserite_protocol_java::packets::serverbound::ServerboundCustomPayloadPacket;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{accept_hdr_async, WebSocketStream};

use crate::auth::{AuthChainData, AuthPayloadKind, IdentityData};
use crate::session::GeyserSession;

pub(super) struct MockApi {
    listener: TcpListener,
}

impl MockApi {
    pub async fn start() -> Self {
        Self { listener: TcpListener::bind("127.0.0.1:0").await.unwrap() }
    }

    pub fn url(&self, scheme: &str) -> String {
        format!("{scheme}://{}/path", self.listener.local_addr().unwrap())
    }

    async fn accept(&self) -> TcpStream {
        let accept = tokio::time::timeout(Duration::from_secs(20), self.listener.accept());
        accept.await.expect("nobody connected").unwrap().0
    }

    /// Whether anyone connects in the next moment
    pub async fn is_asked(&self) -> bool {
        tokio::time::timeout(Duration::from_millis(300), self.listener.accept()).await.is_ok()
    }

    /// Answers the next request, and returns its head and its body. `status` can have headers.
    pub async fn answer(&self, status: &str, body: &Value) -> (String, Value) {
        let mut stream = self.accept().await;
        let mut request = Vec::new();
        let (head, length) = loop {
            assert_ne!(stream.read_buf(&mut request).await.unwrap(), 0);
            let Some(end) = request.windows(4).position(|end| end == b"\r\n\r\n") else { continue };
            let head = String::from_utf8(request[..end].to_vec()).unwrap().to_lowercase();
            let length = head.lines().find_map(|line| line.strip_prefix("content-length: "));
            let length: usize = length.unwrap().parse().unwrap();
            request.drain(..end + 4);
            break (head, length);
        };
        while request.len() < length {
            assert_ne!(stream.read_buf(&mut request).await.unwrap(), 0);
        }
        let body = body.to_string();
        let answer = format!(
            "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(answer.as_bytes()).await.unwrap();
        (head, serde_json::from_slice(&request).unwrap())
    }

    pub async fn websocket(&self) -> MockSocket {
        let mut user_agent = None;
        #[expect(clippy::result_large_err, reason = "tungstenite wants this type")]
        let remember = |request: &Request, response: Response| {
            let header = request.headers().get("user-agent");
            user_agent = header.map(|value| value.to_str().unwrap().to_string());
            Ok(response)
        };
        let stream = accept_hdr_async(self.accept().await, remember).await.unwrap();
        MockSocket { stream, user_agent }
    }
}

pub(super) struct MockSocket {
    stream: WebSocketStream<TcpStream>,
    pub user_agent: Option<String>,
}

impl MockSocket {
    pub async fn send(&mut self, message: Value) {
        self.stream.send(Message::Text(message.to_string())).await.unwrap();
    }

    /// The next message, or `None` if the other side is gone
    pub async fn receive(&mut self) -> Option<Value> {
        loop {
            let next = tokio::time::timeout(Duration::from_secs(20), self.stream.next());
            match next.await.expect("nothing was sent") {
                Some(Ok(Message::Text(message))) => {
                    return Some(serde_json::from_str(&message).unwrap());
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return None,
                Some(Ok(_)) => {}
            }
        }
    }

    pub async fn close(mut self, code: u16) {
        let frame = CloseFrame { code: code.into(), reason: "".into() };
        self.stream.close(Some(frame)).await.unwrap();
        while let Some(Ok(_)) = self.stream.next().await {}
    }
}

/// A player in the world
pub(super) async fn player(token: Option<&str>, chain: &[&str]) -> Arc<GeyserSession> {
    let session = Arc::new(GeyserSession::for_test().await);
    session.set_auth_chain_data(AuthChainData {
        payload_kind: AuthPayloadKind::Token,
        identity: IdentityData::default(),
        xbox_authed: true,
        chain: chain.iter().map(ToString::to_string).collect(),
        token: token.map(str::to_string),
        client_data_jwt: "skin".to_string(),
    });
    session.set_spawned(true);
    session
}

pub(super) fn skin(value: &str) -> Value {
    json!({ "value": value, "signature": "signed" })
}

/// The skins that were sent to Floodgate since the last call, by their value
pub(super) fn sent_skins(session: &GeyserSession) -> Vec<String> {
    let sent = std::mem::take(&mut *session.sent_java_packets.lock());
    let skins = sent.into_iter().map(|(id, packet)| {
        assert_eq!(id, ServerboundCustomPayloadPacket::PACKET_ID);
        let packet = String::from_utf8(packet.to_vec()).unwrap();
        let (_, skin) = packet.split_once("floodgate:skin").unwrap();
        skin.strip_suffix("\0signed").unwrap().to_string()
    });
    skins.collect()
}

/// Waits until skins were sent to Floodgate.
pub(super) async fn next_skins(session: &GeyserSession) -> Vec<String> {
    for _ in 0..1000 {
        let skins = sent_skins(session);
        if !skins.is_empty() {
            return skins;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no skin was sent");
}
