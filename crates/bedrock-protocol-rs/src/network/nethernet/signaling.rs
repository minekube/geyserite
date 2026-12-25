//! The HTTP endpoint clients ping and join through.
//!
//! `GET /v1/join` returns the server status, `POST /v1/join/{network id}` takes an SDP offer and
//! returns the signed answer with every candidate in it. A refusal has no body: the client shows
//! none, and the status says what it needs to know.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/NetherNetHTTPServerSignaling.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/signaling/NetherNetHTTPServerSignaling.java

use std::collections::HashMap;
use std::convert::Infallible;
use std::io;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::header::{HeaderValue, CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, HOST};
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tracing::{debug, warn};

use super::identity::{validate_offer, TokenTrust};
use super::listener::Answerer;
use super::status::ServerStatus;

const MAX_REQUEST_BODY: usize = 8 * 1024;
const MAX_CONNECTIONS_PER_ADDRESS: usize = 8;
const MAX_PENDING_JOINS: usize = 64;
/// A kept connection that goes quiet is one nobody will come back to.
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) struct Signaling {
    answerer: Answerer,
    trust: Arc<dyn TokenTrust>,
    status: Box<dyn Fn(SocketAddr) -> ServerStatus + Send + Sync>,
    pending_joins: Semaphore,
    /// Open connections by address. A single peer could otherwise hold as many as the host has.
    connections: Mutex<HashMap<IpAddr, usize>>,
}

/// Binds the port. A wildcard address takes IPv4 and IPv6, as Java's does.
pub(super) fn listen(address: SocketAddr) -> io::Result<Socket> {
    let bind = |address: SocketAddr| {
        let socket = Socket::new(Domain::for_address(address), Type::STREAM, Some(Protocol::TCP))?;
        if address.is_ipv6() {
            socket.set_only_v6(!address.ip().is_unspecified())?;
        }
        #[cfg(unix)]
        socket.set_reuse_address(true)?;
        socket.set_nonblocking(true)?;
        socket.bind(&address.into())?;
        socket.listen(128)?;
        Ok(socket)
    };
    if address.ip().is_unspecified() && address.is_ipv4() {
        return bind((Ipv6Addr::UNSPECIFIED, address.port()).into()).or_else(|_| bind(address));
    }
    bind(address)
}

impl Signaling {
    pub fn new(
        answerer: Answerer,
        trust: Arc<dyn TokenTrust>,
        status: Box<dyn Fn(SocketAddr) -> ServerStatus + Send + Sync>,
    ) -> Self {
        Self {
            answerer,
            trust,
            status,
            pending_joins: Semaphore::new(MAX_PENDING_JOINS),
            connections: Mutex::default(),
        }
    }

    pub async fn serve(self: Arc<Self>, listener: TcpListener) {
        // Dropped with this task, which closes the connections it holds
        let mut connections = tokio::task::JoinSet::new();
        loop {
            while connections.try_join_next().is_some() {}
            match listener.accept().await {
                Ok((stream, client)) => {
                    let client = SocketAddr::new(client.ip().to_canonical(), client.port());
                    connections.spawn(self.clone().serve_connection(stream, client));
                }
                Err(error) => {
                    warn!("Accepting a signaling connection failed: {error}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }

    async fn serve_connection(self: Arc<Self>, mut stream: TcpStream, client: SocketAddr) {
        let Some(_held) = ConnectionGuard::admit(&self.connections, client.ip()) else {
            debug!("Refused a signaling connection of an address that holds too many");
            return;
        };
        let _ = stream.set_nodelay(true);
        match timeout(IDLE_TIMEOUT, starts_with_tls(&stream)).await {
            Ok(Ok(false)) => {}
            Ok(Ok(true)) => {
                // A client tries HTTPS first. Closed after its hello, it goes on with HTTP
                let mut hello = [0; 4096];
                let _ = stream.try_read(&mut hello);
                let _ = stream.shutdown().await;
                let _ = timeout(Duration::from_secs(1), stream.read(&mut hello)).await;
                return;
            }
            _ => return,
        }
        let Ok(port) = stream.local_addr().map(|local| local.port()) else {
            return;
        };
        let service = service_fn(|request| async {
            Ok::<_, Infallible>(self.respond(request, client, port).await)
        });
        let served = hyper::server::conn::http1::Builder::new()
            .timer(TokioTimer::new())
            .header_read_timeout(IDLE_TIMEOUT)
            .max_buf_size(16 * 1024)
            .serve_connection(TokioIo::new(stream), service)
            .await;
        if let Err(error) = served {
            // Routine on an internet facing port
            debug!("Closing a signaling connection: {error}");
        }
    }

    async fn respond(&self, request: Request<Incoming>, client: SocketAddr, port: u16) -> Response<Full<Bytes>> {
        let path = request.uri().path();
        if path == "/v1/join" {
            if request.method() != Method::GET {
                return refusal(StatusCode::METHOD_NOT_ALLOWED);
            }
            return with_body((self.status)(client).to_json(), "application/json");
        }
        let Some(network_id) = path.strip_prefix("/v1/join/") else {
            return refusal(StatusCode::NOT_FOUND);
        };
        if request.method() != Method::POST {
            return refusal(StatusCode::METHOD_NOT_ALLOWED);
        }
        if network_id.is_empty() || network_id.contains('/') {
            return refusal(StatusCode::NOT_FOUND);
        }

        let typed = request
            .headers()
            .get(HOST)
            .and_then(|host| host.to_str().ok())
            .and_then(|host| self.answerer.typed_endpoint(host, port));
        let body = Limited::new(request.into_body(), MAX_REQUEST_BODY).collect();
        let offer = match timeout(IDLE_TIMEOUT, body).await {
            Ok(Ok(body)) => String::from_utf8_lossy(&body.to_bytes()).into_owned(),
            Ok(Err(error)) if error.is::<http_body_util::LengthLimitError>() => {
                return closing(StatusCode::PAYLOAD_TOO_LARGE);
            }
            _ => return closing(StatusCode::BAD_REQUEST),
        };
        match timeout(ANSWER_TIMEOUT, self.join(&offer, client, typed)).await {
            Ok(Ok(answer)) => with_body(answer, "application/sdp"),
            Ok(Err(status)) => refusal(status),
            Err(_) => {
                warn!("Refused a join, its identity token could not be checked in time");
                refusal(StatusCode::GATEWAY_TIMEOUT)
            }
        }
    }

    async fn join(&self, offer: &str, client: SocketAddr, typed: Option<SocketAddr>) -> Result<String, StatusCode> {
        // Ahead of the signature check, so a flood cannot make us verify its way to the limit
        let Ok(_pending) = self.pending_joins.try_acquire() else {
            warn!("Refusing joins, {MAX_PENDING_JOINS} are already waiting for an answer");
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        };
        let player = validate_offer(offer, self.trust.as_ref()).await.map_err(|reason| {
            debug!("Refused an offer: {reason}");
            StatusCode::UNAUTHORIZED
        })?;
        self.answerer.answer(offer, player, client, typed).map_err(|reason| {
            warn!("No SDP answer for an offer: {reason}");
            StatusCode::INTERNAL_SERVER_ERROR
        })
    }
}

/// Whether a connection opens with a TLS record, which takes its first five bytes to tell.
async fn starts_with_tls(stream: &TcpStream) -> io::Result<bool> {
    let mut start = [0; 5];
    loop {
        match stream.peek(&mut start).await? {
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            _ if !(20..=24).contains(&start[0]) => return Ok(false),
            5 => return Ok(start[1] == 3),
            // The rest is on its way, and peeking does not wait for it
            _ => tokio::time::sleep(Duration::from_millis(10)).await,
        }
    }
}

fn with_body(body: String, content_type: &'static str) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::new(Bytes::from(body)));
    response.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
}

fn refusal(status: StatusCode) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::default());
    *response.status_mut() = status;
    response.headers_mut().insert(CONTENT_LENGTH, HeaderValue::from_static("0"));
    response
}

/// A refusal of a request that was not read to its end, so the connection is of no further use.
fn closing(status: StatusCode) -> Response<Full<Bytes>> {
    let mut response = refusal(status);
    response.headers_mut().insert(CONNECTION, HeaderValue::from_static("close"));
    response
}

/// Counts a connection against its address until it is closed.
struct ConnectionGuard<'a> {
    connections: &'a Mutex<HashMap<IpAddr, usize>>,
    address: IpAddr,
}

impl<'a> ConnectionGuard<'a> {
    fn admit(connections: &'a Mutex<HashMap<IpAddr, usize>>, address: IpAddr) -> Option<Self> {
        let mut held = connections.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let count = held.entry(address).or_default();
        if *count >= MAX_CONNECTIONS_PER_ADDRESS {
            return None;
        }
        *count += 1;
        Some(Self { connections, address })
    }
}

impl Drop for ConnectionGuard<'_> {
    fn drop(&mut self) {
        let mut held = self.connections.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(count) = held.get_mut(&self.address) {
            *count -= 1;
            if *count == 0 {
                held.remove(&self.address);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::identity::tests::{claims_of, player_offer};
    use super::super::{AnyToken, NetherNetConfig, NetherNetListener, OperatorIdentity};
    use super::*;
    use p384::ecdsa::SigningKey;

    const OFFER: &str = "v=0\r\no=rtc 1 0 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=setup:actpass\r\n\
        m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\nc=IN IP4 0.0.0.0\r\na=mid:0\r\na=sctp-port:5000\r\n\
        a=ice-ufrag:abcd\r\na=ice-pwd:0123456789012345678901\r\n\
        a=fingerprint:sha-256 00:01:02:03:04:05:06:07:08:09:0A:0B:0C:0D:0E:0F:10:11:12:13:14:15:16:17:18:19:1A:1B:1C:1D:1E:1F\r\n";

    async fn server() -> NetherNetListener {
        NetherNetListener::bind(NetherNetConfig {
            signaling_address: "127.0.0.1:0".parse().unwrap(),
            webrtc_port: 0,
            advertised_addresses: Vec::new(),
            identity: OperatorIdentity::generate("Test"),
            trust: Arc::new(AnyToken),
            status: Box::new(|_| ServerStatus {
                motd: "Hello".to_owned(),
                sub_motd: "There".to_owned(),
                protocol: 1,
                version: "1".to_owned(),
                players: 0,
                max_players: 1,
                self_signed_auth: true,
            }),
            on_join_failed: Box::new(|_| {}),
        })
        .await
        .unwrap()
    }

    /// The status line, the headers and the body of one response, leaving the connection open.
    async fn exchange(stream: &mut TcpStream, request: &str) -> (String, String) {
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut read = Vec::new();
        let head = loop {
            if let Some(end) = read.windows(4).position(|window| window == b"\r\n\r\n") {
                break end + 4;
            }
            assert_ne!(stream.read_buf(&mut read).await.unwrap(), 0, "closed without a response");
        };
        let headers = String::from_utf8(read[..head].to_vec()).unwrap();
        let length: usize = headers
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .expect("every response has a length")
            .parse()
            .unwrap();
        while read.len() < head + length {
            assert_ne!(stream.read_buf(&mut read).await.unwrap(), 0, "closed within a body");
        }
        assert_eq!(read.len(), head + length);
        (headers, String::from_utf8(read[head..].to_vec()).unwrap())
    }

    fn post(path: &str, body: &str) -> String {
        format!("POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n\r\n{body}", body.len())
    }

    #[tokio::test]
    async fn answers_requests_on_one_connection() {
        let server = server().await;
        let mut stream = TcpStream::connect(server.signaling_address()).await.unwrap();

        let (headers, body) = exchange(&mut stream, "GET /v1/join HTTP/1.1\r\nHost: a\r\n\r\n").await;
        assert!(headers.starts_with("HTTP/1.1 200 OK\r\n"), "{headers}");
        assert!(headers.contains("content-type: application/json\r\n"), "{headers}");
        assert!(body.starts_with(r#"{"dataVersion":7,"name":"Hello","#), "{body}");

        for (request, status) in [
            ("GET / HTTP/1.1\r\nHost: a\r\n\r\n".to_owned(), "404 Not Found"),
            ("GET /v1/join/1 HTTP/1.1\r\nHost: a\r\n\r\n".to_owned(), "405 Method Not Allowed"),
            (post("/v1/join", ""), "405 Method Not Allowed"),
            (post("/v1/join/", ""), "404 Not Found"),
            (post("/v1/join/1/2", ""), "404 Not Found"),
            (post("/v1/join/1", OFFER), "401 Unauthorized"),
        ] {
            let (headers, body) = exchange(&mut stream, &request).await;
            assert!(headers.starts_with(&format!("HTTP/1.1 {status}\r\n")), "{request} got {headers}");
            assert_eq!(body, "");
        }

        let key = SigningKey::random(&mut rand::rngs::OsRng);
        let offer = player_offer(OFFER, &key, claims_of(&key));
        let (headers, body) = exchange(&mut stream, &post("/v1/join/1", &offer)).await;
        assert!(headers.starts_with("HTTP/1.1 200 OK\r\n"), "{headers}");
        assert!(headers.contains("content-type: application/sdp\r\n"), "{headers}");
        assert!(body.starts_with("v=0\r\n") && body.contains("a=identity:"), "{body}");
        assert!(body.contains(&format!("m=application {} UDP/DTLS/SCTP", server.webrtc_port())), "{body}");
    }

    #[tokio::test]
    async fn does_not_read_an_endless_offer() {
        let server = server().await;
        let mut stream = TcpStream::connect(server.signaling_address()).await.unwrap();
        let (headers, _) = exchange(&mut stream, &post("/v1/join/1", &"a".repeat(MAX_REQUEST_BODY + 1))).await;
        assert!(headers.starts_with("HTTP/1.1 413 "), "{headers}");
        assert!(headers.contains("connection: close\r\n"), "{headers}");
    }

    #[tokio::test]
    async fn closes_after_a_tls_hello_so_the_client_goes_on_with_http() {
        let server = server().await;
        let mut stream = TcpStream::connect(server.signaling_address()).await.unwrap();
        stream.write_all(&[22, 3]).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        stream.write_all(&[1, 0, 1, 1, 2, 3]).await.unwrap();
        let mut read = Vec::new();
        let closed = timeout(Duration::from_secs(5), stream.read_to_end(&mut read)).await;
        assert!(matches!(closed, Ok(Ok(0))), "{closed:?}");
    }

    #[tokio::test]
    async fn one_address_holds_only_so_many_connections() {
        let server = server().await;
        let ping = "GET /v1/join HTTP/1.1\r\nHost: a\r\n\r\n";
        let mut held = Vec::new();
        for _ in 0..MAX_CONNECTIONS_PER_ADDRESS {
            let mut stream = TcpStream::connect(server.signaling_address()).await.unwrap();
            exchange(&mut stream, ping).await;
            held.push(stream);
        }
        let mut refused = TcpStream::connect(server.signaling_address()).await.unwrap();
        let mut read = Vec::new();
        let closed = timeout(Duration::from_secs(5), refused.read_to_end(&mut read)).await;
        assert!(matches!(closed, Ok(Ok(0))), "{closed:?}");

        // A place gets free with the connection that held it
        held.pop();
        let mut admitted = false;
        for _ in 0..100 {
            let mut stream = TcpStream::connect(server.signaling_address()).await.unwrap();
            let _ = stream.write_all(ping.as_bytes()).await;
            if stream.read(&mut [0; 16]).await.is_ok_and(|read| read > 0) {
                admitted = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(admitted);
    }
}
