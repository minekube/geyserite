//! A websocket connection to the Global API that notices when it's lost
//!
//! Does what Geyser gets from the `WebSocketClient` of Java-WebSocket.
//!
//! No Java counterpart: Geyser gets this from the library Java-WebSocket.

use std::time::Duration;

use bytes::Bytes;
use futures::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::time::{Instant, Interval, MissedTickBehavior};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{header::USER_AGENT, HeaderValue};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{client_async_tls_with_config, MaybeTlsStream, WebSocketStream};

use crate::util::web::ConnectError;
use crate::util::web_utils::resolve_host;

/// `CloseFrame.ABNORMAL_CLOSE`, for connections that ended without a word
const ABNORMAL_CLOSE: u16 = 1006;

/// The messages are small, and the default of 128 KiB would stay for as long as the connection
const READ_BUFFER: usize = 4 * 1024;

pub(super) enum Event {
    Message(String),
    Closed { code: u16, reason: String },
}

pub(super) struct Socket {
    stream: Box<WebSocketStream<MaybeTlsStream<TcpStream>>>,
    ping: Interval,
    last_pong: Instant,
}

impl Socket {
    /// `ping_every` is what Java calls the connection lost timeout.
    pub async fn connect(
        url: &str,
        user_agent: Option<&str>,
        connect_timeout: Duration,
        ping_every: Duration,
    ) -> Result<Self, ConnectError> {
        let other = |error: Error| ConnectError::Other(error.to_string());
        let mut request = url.into_client_request().map_err(other)?;
        if let Some(user_agent) = user_agent {
            let value = HeaderValue::from_str(user_agent).map_err(|error| ConnectError::Other(error.to_string()))?;
            request.headers_mut().insert(USER_AGENT, value);
        }
        let uri = request.uri();
        let port = uri.port_u16().unwrap_or(if uri.scheme_str() == Some("ws") { 80 } else { 443 });
        let hosts = resolve_host(uri.host().unwrap_or_default(), port).await?;
        let stream = tokio::time::timeout(connect_timeout, TcpStream::connect(hosts.as_slice()))
            .await
            .map_err(|_| ConnectError::Other("Connect timed out".to_string()))??;
        let config = WebSocketConfig::default().read_buffer_size(READ_BUFFER);
        let connected = client_async_tls_with_config(request, stream, Some(config), None).await;
        let (stream, _) = connected.map_err(|error| match error {
            Error::Io(error) => ConnectError::from(error),
            // The server is there, but has no websocket for us at the moment
            Error::Tls(_) | Error::Http(_) | Error::Protocol(_) => ConnectError::Unreachable(error.to_string()),
            error => other(error),
        })?;
        let mut ping = tokio::time::interval(ping_every);
        ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
        ping.reset();
        Ok(Self { stream: Box::new(stream), ping, last_pong: Instant::now() })
    }

    /// Returns whether the message was sent. If it wasn't, the connection is lost, which
    /// [`Self::next`] tells too.
    pub async fn send(&mut self, message: String) -> bool {
        let sent = self.stream.send(Message::text(message));
        matches!(tokio::time::timeout(lost_after(&self.ping), sent).await, Ok(Ok(())))
    }

    /// Nothing gets lost if this is cancelled.
    pub async fn next(&mut self) -> Event {
        let lost = || Event::Closed { code: ABNORMAL_CLOSE, reason: String::new() };
        loop {
            tokio::select! {
                _ = self.ping.tick() => {
                    if self.last_pong.elapsed() > lost_after(&self.ping)
                        || self.stream.send(Message::Ping(Bytes::new())).await.is_err()
                    {
                        return lost();
                    }
                }
                message = self.stream.next() => match message {
                    Some(Ok(Message::Text(message))) => return Event::Message(message.as_str().to_owned()),
                    Some(Ok(Message::Pong(_))) => self.last_pong = Instant::now(),
                    Some(Ok(Message::Close(Some(frame)))) => {
                        return Event::Closed {
                            code: frame.code.into(),
                            reason: frame.reason.as_str().to_owned(),
                        }
                    }
                    Some(Ok(Message::Close(None)) | Err(_)) | None => return lost(),
                    Some(Ok(_)) => {}
                }
            }
        }
    }

    /// Says goodbye, or answers the goodbye of the server, without anyone having to wait for it.
    pub fn close(mut self) {
        tokio::spawn(async move {
            let _ = tokio::time::timeout(Duration::from_secs(5), async {
                let _ = (*self.stream).close(None).await;
                while let Some(Ok(_)) = self.stream.next().await {}
            })
            .await;
        });
    }
}

fn lost_after(ping: &Interval) -> Duration {
    ping.period() * 3 / 2
}
