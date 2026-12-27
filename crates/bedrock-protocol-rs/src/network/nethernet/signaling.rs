//! The HTTP endpoint clients ping and join through.
//!
//! `GET /v1/join` returns the server status, `POST /v1/join/{network id}` takes an SDP offer and
//! returns the signed answer with every candidate in it. A refusal has no body: the client shows
//! none, and the status says what it needs to know.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/NetherNetHTTPServerSignaling.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/signaling/NetherNetHTTPServerSignaling.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/OptionalProxyProtocol.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/signaling/OptionalProxyProtocol.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/ConnectionLimiter.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/signaling/ConnectionLimiter.java

use std::collections::HashMap;
use std::convert::Infallible;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use bytes::{Bytes, BytesMut};
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::header::{HeaderMap, HeaderName, HeaderValue, CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, HOST, UPGRADE};
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use rak_rs::proxy_protocol::{self, HeaderError};
use rak_rs::Throttle;
use socket2::{Domain, Protocol, Socket, Type};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tokio_rustls::TlsAcceptor;
use tracing::{debug, warn};

use super::address::{AddressSource, SourcedAddress};
use super::bind::dual_stack;
use super::endpoint::parse_ip;
use super::identity::{validate_offer, TokenTrust};
use super::listener::Answerer;
use super::status::ServerStatus;
use super::throttle::JoinThrottle;
use super::tls::Https;
use crate::network::IpRangeSet;

const MAX_REQUEST_BODY: usize = 8 * 1024;
const MAX_CONNECTIONS_PER_ADDRESS: usize = 8;
const MAX_PENDING_JOINS: usize = 64;
/// A kept connection that goes quiet is one nobody will come back to.
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
const FORWARDED_FOR: &str = "x-forwarded-for";
/// Signaling sets these itself, or they frame the response.
const RESERVED_HEADERS: [&str; 7] =
    ["content-length", "content-type", "content-encoding", "transfer-encoding", "connection", "keep-alive", "upgrade"];

pub(super) struct Settings {
    pub trust: Arc<dyn TokenTrust>,
    pub status: Box<dyn Fn(SocketAddr) -> ServerStatus + Send + Sync>,
    pub https: Option<Https>,
    pub response_headers: HeaderMap,
    pub forwarded_for_proxies: IpRangeSet,
    pub proxy_protocol_proxies: IpRangeSet,
    pub throttle: Option<Throttle>,
    pub on_join_throttled: Box<dyn Fn(SocketAddr) + Send + Sync>,
    pub log_addresses: Box<dyn Fn() -> bool + Send + Sync>,
}

pub(super) struct Signaling {
    answerer: Answerer,
    settings: Settings,
    pending_joins: Semaphore,
    /// One at a time, so that a flood of offers keeps one core busy at most.
    validating: tokio::sync::Mutex<()>,
    /// Open connections by address. A single peer could otherwise hold as many as the host has.
    connections: Mutex<HashMap<IpAddr, usize>>,
    joins: Arc<JoinThrottle>,
}

/// Headers to send with every response, none by default.
#[derive(Debug, Clone, Default)]
pub struct ResponseHeaders(pub(super) HeaderMap);

impl ResponseHeaders {
    /// Fails if they would break a response.
    pub fn new(headers: &[(String, String)]) -> Result<Self, String> {
        let mut read = HeaderMap::new();
        for (name, value) in headers {
            if RESERVED_HEADERS.contains(&name.to_ascii_lowercase().as_str()) {
                return Err(format!("Signaling sets the {name} header itself"));
            }
            let header = HeaderName::try_from(name).map_err(|_| format!("\"{name}\" is not a header name"))?;
            let value =
                HeaderValue::try_from(value).map_err(|_| format!("The value of the {name} header is invalid"))?;
            read.append(header, value);
        }
        Ok(Self(read))
    }
}

/// Binds the port. A wildcard address takes IPv4 and IPv6.
pub(super) fn listen(address: SocketAddr) -> io::Result<Socket> {
    dual_stack(address, |address| {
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
    })
}

/// One signaling connection.
struct Client {
    /// The other end of the connection, which may be a proxy.
    peer: SocketAddr,
    /// Who a PROXY protocol header says it speaks for.
    declared: Option<SocketAddr>,
    /// The port of this side.
    port: u16,
    encrypted: bool,
}

impl Signaling {
    pub fn new(answerer: Answerer, settings: Settings) -> Self {
        Self {
            answerer,
            joins: JoinThrottle::new(settings.throttle),
            settings,
            pending_joins: Semaphore::new(MAX_PENDING_JOINS),
            validating: tokio::sync::Mutex::default(),
            connections: Mutex::default(),
        }
    }

    pub async fn serve(self: Arc<Self>, listener: TcpListener) {
        // Dropped with this task, which closes the connections it holds
        let mut connections = tokio::task::JoinSet::new();
        // Fetches the keys now rather than under the first join
        let trust = self.settings.trust.clone();
        connections.spawn(async move { trust.prepare().await });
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

    /// Whether this peer speaks for others, so nothing it does tells about a single client.
    fn is_proxy(&self, peer: IpAddr) -> bool {
        self.settings.proxy_protocol_proxies.contains(peer) || self.settings.forwarded_for_proxies.contains(peer)
    }

    async fn serve_connection(self: Arc<Self>, mut stream: TcpStream, peer: SocketAddr) {
        let _held = if self.is_proxy(peer.ip()) {
            None
        } else {
            let Some(held) = ConnectionGuard::admit(&self.connections, peer.ip()) else {
                debug!("Refused a signaling connection of an address that holds too many");
                return;
            };
            Some(held)
        };
        let _ = stream.set_nodelay(true);
        let Ok(port) = stream.local_addr().map(|local| local.port()) else {
            return;
        };
        let mut client = Client { peer, declared: None, port, encrypted: false };
        let mut read = BytesMut::new();
        let opening = async {
            if self.settings.proxy_protocol_proxies.contains(peer.ip()) {
                client.declared = read_proxy_header(&mut stream, &mut read).await?;
            }
            starts_with_tls(&mut stream, &mut read).await
        };
        let Ok(Ok(tls)) = timeout(IDLE_TIMEOUT, opening).await else {
            return;
        };
        if !tls {
            self.serve_http(resume(stream, read), client).await;
            return;
        }
        let Some(Https(config)) = &self.settings.https else {
            // A client tries HTTPS first. Closed after its hello, it goes on with HTTP
            let _ = stream.try_read(&mut [0; 4096]);
            let _ = stream.shutdown().await;
            let _ = timeout(Duration::from_secs(1), stream.read(&mut [0; 4096])).await;
            return;
        };
        client.encrypted = true;
        match timeout(IDLE_TIMEOUT, TlsAcceptor::from(config.clone()).accept(resume(stream, read))).await {
            Ok(Ok(stream)) => self.serve_http(stream, client).await,
            Ok(Err(error)) => debug!("Closing a signaling connection: {error}"),
            Err(_) => {}
        }
    }

    async fn serve_http(&self, stream: impl AsyncRead + AsyncWrite + Unpin, client: Client) {
        let quiet = Quiet::default();
        let service = service_fn(|request| async {
            let _busy = quiet.interrupt();
            Ok::<_, Infallible>(self.answer(request, &client).await)
        });
        let served = hyper::server::conn::http1::Builder::new()
            .max_buf_size(16 * 1024)
            .serve_connection(TokioIo::new(stream), service);
        tokio::select! {
            served = served => if let Err(error) = served {
                // Routine on an internet facing port
                debug!("Closing a signaling connection: {error}");
            },
            // Also ends one whose client asks and asks without reading the answers
            () = quiet.lasts(IDLE_TIMEOUT) => {}
        }
    }

    /// Answers a request, with the configured headers and a line in the log.
    async fn answer(&self, request: Request<Incoming>, client: &Client) -> Response<Full<Bytes>> {
        let started = Instant::now();
        let from = self.client_address(client, request.headers());
        let asked = format!("{} {}", request.method(), request.uri());
        let mut response = self.respond(request, client, from).await;
        for (name, value) in &self.settings.response_headers {
            response.headers_mut().append(name, value.clone());
        }
        debug!(
            "{} {asked} -> {} ({} ms)",
            self.described(from),
            response.status().as_u16(),
            started.elapsed().as_millis()
        );
        response
    }

    /// Ported from: org/cloudburstmc/netty/util/http/HttpLoggingHandler.java
    fn described(&self, client: SourcedAddress) -> String {
        match ((self.settings.log_addresses)(), client.via) {
            (false, _) => "<IP address withheld>".to_owned(),
            (true, None) => client.address.to_string(),
            (true, Some(via)) => format!("{} via {via}", client.address),
        }
    }

    /// Where a request comes from, as far as a trusted proxy or else the connection says.
    fn client_address(&self, client: &Client, headers: &HeaderMap) -> SourcedAddress {
        let Client { peer, declared, .. } = *client;
        if let Some(address) = declared {
            return SourcedAddress { address, source: AddressSource::SignalingProxyProtocol, via: Some(peer) };
        }
        let direct = SourcedAddress { address: peer, source: AddressSource::Signaling, via: None };
        let proxies = &self.settings.forwarded_for_proxies;
        let forwarded = headers.get(FORWARDED_FOR).and_then(|value| value.to_str().ok());
        let Some(forwarded) = forwarded.filter(|_| proxies.contains(peer.ip())) else {
            return direct;
        };
        // Each trusted proxy appends where it took the request from, and anything left of that is
        // whatever the client sent, so the client is the last entry no trusted proxy accounts for
        let mut client = None;
        for entry in forwarded.rsplit(',').map(str::trim) {
            let literal = entry.strip_prefix('[').and_then(|entry| entry.strip_suffix(']')).unwrap_or(entry);
            let Some(address) = parse_ip(literal) else {
                return direct;
            };
            client = Some(address);
            if !proxies.contains(address) {
                break;
            }
        }
        client.map_or(direct, |address| SourcedAddress {
            address: SocketAddr::new(address, peer.port()),
            source: AddressSource::SignalingForwardedFor,
            via: Some(peer),
        })
    }

    async fn respond(
        &self,
        request: Request<Incoming>,
        client: &Client,
        from: SourcedAddress,
    ) -> Response<Full<Bytes>> {
        if self.settings.https.is_some() && !client.encrypted {
            // Joining over plain HTTP would show the client a warning about the server's identity
            let mut response = refusal(StatusCode::UPGRADE_REQUIRED);
            response.headers_mut().insert(UPGRADE, HeaderValue::from_static("TLS/1.2, HTTP/1.1"));
            return response;
        }
        let path = request.uri().path();
        if path == "/v1/join" {
            if request.method() != Method::GET {
                return refusal(StatusCode::METHOD_NOT_ALLOWED);
            }
            return with_body((self.settings.status)(from.address).to_json(), "application/json");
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

        // Behind a proxy this names the proxy
        let host = request.headers().get(HOST).filter(|_| !self.is_proxy(client.peer.ip()));
        let typed =
            host.and_then(|host| host.to_str().ok()).and_then(|host| self.answerer.typed_endpoint(host, client.port));
        let body = Limited::new(request.into_body(), MAX_REQUEST_BODY).collect();
        let offer = match timeout(IDLE_TIMEOUT, body).await {
            Ok(Ok(body)) => String::from_utf8_lossy(&body.to_bytes()).into_owned(),
            Ok(Err(error)) if error.is::<http_body_util::LengthLimitError>() => {
                return closing(StatusCode::PAYLOAD_TOO_LARGE);
            }
            _ => return closing(StatusCode::BAD_REQUEST),
        };
        match timeout(ANSWER_TIMEOUT, self.join(&offer, from, typed)).await {
            Ok(Ok(answer)) => with_body(answer, "application/sdp"),
            Ok(Err(status)) => refusal(status),
            Err(_) => {
                warn!("Refused a join, its identity token could not be checked in time");
                refusal(StatusCode::GATEWAY_TIMEOUT)
            }
        }
    }

    async fn join(&self, offer: &str, client: SourcedAddress, typed: Option<SocketAddr>) -> Result<String, StatusCode> {
        // Ahead of the signature check, so a flood cannot make us verify its way to the limit
        let Ok(_pending) = self.pending_joins.try_acquire() else {
            warn!("Refusing joins, {MAX_PENDING_JOINS} are already waiting for an answer");
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        };
        let validated = {
            let _turn = self.validating.lock().await;
            validate_offer(offer, self.settings.trust.as_ref()).await
        };
        let player = validated.map_err(|reason| {
            debug!("Refused an offer: {reason}");
            StatusCode::UNAUTHORIZED
        })?;
        // Many players can have the address of a proxy that doesn't tell theirs
        let place = if self.is_proxy(client.address.ip()) {
            None
        } else {
            let Some(place) = self.joins.enter(client.address.ip()) else {
                (self.settings.on_join_throttled)(client.address);
                return Err(StatusCode::INTERNAL_SERVER_ERROR);
            };
            Some(place)
        };
        self.answerer.answer(offer, player, client, typed, place).map_err(|reason| {
            warn!("No SDP answer for an offer: {reason}");
            StatusCode::INTERNAL_SERVER_ERROR
        })
    }
}

/// Since when a connection waits for its client.
struct Quiet(Mutex<Option<tokio::time::Instant>>);

impl Default for Quiet {
    fn default() -> Self {
        Self(Mutex::new(Some(tokio::time::Instant::now())))
    }
}

impl Quiet {
    fn set(&self, since: Option<tokio::time::Instant>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = since;
    }

    /// Stops the clock until the guard is dropped.
    fn interrupt(&self) -> impl Drop + '_ {
        struct Busy<'a>(&'a Quiet);
        impl Drop for Busy<'_> {
            fn drop(&mut self) {
                self.0.set(Some(tokio::time::Instant::now()));
            }
        }
        self.set(None);
        Busy(self)
    }

    /// Returns once the client was waited for this long.
    async fn lasts(&self, limit: Duration) {
        loop {
            let since = *self.0.lock().unwrap_or_else(PoisonError::into_inner);
            let left = limit.saturating_sub(since.map_or(Duration::ZERO, |since| since.elapsed()));
            if left.is_zero() {
                return;
            }
            tokio::time::sleep(left).await;
        }
    }
}

/// Reads on. Fails once the client is done.
async fn read_more(stream: &mut TcpStream, read: &mut BytesMut) -> io::Result<()> {
    match stream.read_buf(read).await? {
        0 => Err(io::ErrorKind::UnexpectedEof.into()),
        _ => Ok(()),
    }
}

/// The client a PROXY protocol header names. A proxy may also send none and speak plain HTTP or TLS.
async fn read_proxy_header(stream: &mut TcpStream, read: &mut BytesMut) -> io::Result<Option<SocketAddr>> {
    loop {
        match proxy_protocol::decode(read) {
            Ok(header) => {
                let _ = read.split_to(header.length);
                return Ok(header.source.map(|client| SocketAddr::new(client.ip().to_canonical(), client.port())));
            }
            Err(HeaderError::Incomplete) => read_more(stream, read).await?,
            Err(HeaderError::Missing) => return Ok(None),
            Err(error @ HeaderError::Malformed(_)) => {
                debug!("Closing a signaling connection of a proxy: {error}");
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
    }
}

/// Whether a connection opens with a TLS record, which takes its first five bytes to tell.
async fn starts_with_tls(stream: &mut TcpStream, read: &mut BytesMut) -> io::Result<bool> {
    loop {
        match read[..] {
            [first, ..] if !(20..=24).contains(&first) => return Ok(false),
            [_, major, _, _, _, ..] => return Ok(major == 3),
            _ => read_more(stream, read).await?,
        }
    }
}

/// The stream from where it began, with what was read of it already put back.
fn resume(stream: TcpStream, read: BytesMut) -> impl AsyncRead + AsyncWrite + Unpin {
    let (rest, write) = stream.into_split();
    tokio::io::join(io::Cursor::new(read.freeze()).chain(rest), write)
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
        let mut held = connections.lock().unwrap_or_else(PoisonError::into_inner);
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
        let mut held = self.connections.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = held.get_mut(&self.address) {
            *count -= 1;
            if *count == 0 {
                held.remove(&self.address);
            }
        }
    }
}

/// Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/HttpSignalingRequestTest.java
/// Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/ForwardedForTest.java
/// Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/ProxyProtocolTest.java
/// Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/SharedPortSignalingTest.java
#[cfg(test)]
mod tests {
    use super::super::mux::UdpMux;
    use super::super::tests::{config, exchange, localhost, offer, post, proxy_header, SOON};
    use super::super::tls::tests::{rsa_signed, self_signed};
    use super::super::{AnyToken, NetherNetConfig, NetherNetListener, OperatorIdentity};
    use super::*;
    use rustls::pki_types::ServerName;

    const PING: &str = "GET /v1/join HTTP/1.1\r\nHost: a\r\n\r\n";

    async fn bind(config: NetherNetConfig) -> NetherNetListener {
        NetherNetListener::bind(config).await.unwrap()
    }

    async fn connect(server: &NetherNetListener) -> TcpStream {
        TcpStream::connect(("127.0.0.1", server.signaling_address().port())).await.unwrap()
    }

    async fn is_closed(mut stream: TcpStream) -> bool {
        matches!(timeout(SOON, stream.read_to_end(&mut Vec::new())).await, Ok(Ok(0) | Err(_)))
    }

    fn signed_offer() -> String {
        let mut rtc = str0m::Rtc::builder().build(Instant::now());
        offer(&mut rtc, "candidate:1 1 UDP 1 127.0.0.1 9 typ host")
    }

    fn supports_proxies() -> ResponseHeaders {
        ResponseHeaders::new(&[("X-Host-Supports".to_owned(), "proxy-protocol".to_owned())]).unwrap()
    }

    /// A server that also tells the addresses it answered pings of.
    async fn watched(config: NetherNetConfig) -> (NetherNetListener, Arc<Mutex<Vec<SocketAddr>>>) {
        let seen = Arc::<Mutex<Vec<SocketAddr>>>::default();
        let (told, answer) = (seen.clone(), super::super::tests::config().status);
        let status = move |client| {
            told.lock().unwrap().push(client);
            answer(client)
        };
        (bind(NetherNetConfig { status: Box::new(status), ..config }).await, seen)
    }

    #[test]
    fn a_port_another_program_has_for_ipv4_is_refused() {
        let other = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let port = other.local_addr().unwrap().port();
        for wildcard in ["0.0.0.0", "::"] {
            let refused = listen(SocketAddr::new(wildcard.parse().unwrap(), port)).err().map(|error| error.kind());
            assert_eq!(refused, Some(io::ErrorKind::AddrInUse), "{wildcard}");
        }
    }

    #[tokio::test]
    async fn answers_requests_on_one_connection() {
        let server = bind(config()).await;
        let mut stream = connect(&server).await;

        let (headers, body) = exchange(&mut stream, PING).await;
        assert!(headers.starts_with("HTTP/1.1 200 OK\r\n"), "{headers}");
        assert!(headers.contains("content-type: application/json\r\n"), "{headers}");
        assert!(body.starts_with(r#"{"dataVersion":7,"name":"Hello","#), "{body}");

        for (request, status) in [
            ("GET / HTTP/1.1\r\nHost: a\r\n\r\n".to_owned(), "404 Not Found"),
            ("GET /v1 HTTP/1.1\r\nHost: a\r\n\r\n".to_owned(), "404 Not Found"),
            ("GET /v1/join/1 HTTP/1.1\r\nHost: a\r\n\r\n".to_owned(), "405 Method Not Allowed"),
            (post("/v1/join", "", ""), "405 Method Not Allowed"),
            (post("/v1/joining/1", "", ""), "404 Not Found"),
            (post("/v1/join/", "", ""), "404 Not Found"),
            (post("/v1/join/1/2", "", ""), "404 Not Found"),
            (post("/v1/join/1", "", "not an offer"), "401 Unauthorized"),
        ] {
            let (headers, body) = exchange(&mut stream, &request).await;
            assert!(headers.starts_with(&format!("HTTP/1.1 {status}\r\n")), "{request} got {headers}");
            assert_eq!(body, "");
        }

        let (headers, body) = exchange(&mut stream, &post("/v1/join/1", "", &signed_offer())).await;
        assert!(headers.starts_with("HTTP/1.1 200 OK\r\n"), "{headers}");
        assert!(headers.contains("content-type: application/sdp\r\n"), "{headers}");
        assert!(body.starts_with("v=0\r\n") && body.contains("a=identity:"), "{body}");
        assert!(body.contains(&format!("m=application {} UDP/DTLS/SCTP", server.webrtc_port())), "{body}");

        let (headers, _) = exchange(&mut stream, "GET /v1/join HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").await;
        assert!(headers.contains("connection: close\r\n"), "{headers}");
        assert!(is_closed(stream).await);
    }

    #[tokio::test]
    async fn does_not_read_an_endless_offer() {
        let server = bind(config()).await;
        let mut stream = connect(&server).await;
        let (headers, _) = exchange(&mut stream, &post("/v1/join/1", "", &"a".repeat(MAX_REQUEST_BODY + 1))).await;
        assert!(headers.starts_with("HTTP/1.1 413 "), "{headers}");
        assert!(headers.contains("connection: close\r\n"), "{headers}");
    }

    #[tokio::test]
    async fn closes_after_a_tls_hello_so_the_client_goes_on_with_http() {
        let server = bind(config()).await;
        let mut stream = connect(&server).await;
        stream.write_all(&[22, 3]).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        stream.write_all(&[1, 0, 1, 1, 2, 3]).await.unwrap();
        assert!(is_closed(stream).await);
    }

    #[tokio::test]
    async fn serves_https_on_the_same_port_and_nothing_without_it() {
        for (https, certificate) in [self_signed(), rsa_signed()] {
            serves_https(https, certificate).await;
        }
    }

    async fn serves_https(https: Https, certificate: rustls::pki_types::CertificateDer<'static>) {
        let server = bind(NetherNetConfig {
            https: Some(https),
            response_headers: supports_proxies(),
            proxy_protocol_proxies: localhost().await,
            ..config()
        })
        .await;
        let mut plain = connect(&server).await;
        for request in [PING.to_owned(), post("/v1/join/1", "", &signed_offer())] {
            let (headers, body) = exchange(&mut plain, &request).await;
            assert!(headers.starts_with("HTTP/1.1 426 "), "{headers}");
            assert!(headers.contains("upgrade: TLS/1.2, HTTP/1.1\r\n"), "{headers}");
            assert!(headers.contains("x-host-supports: proxy-protocol\r\n"), "{headers}");
            assert_eq!(body, "");
        }

        let mut roots = rustls::RootCertStore::empty();
        roots.add(certificate).unwrap();
        #[expect(deprecated, reason = "it has no post-quantum key exchange")]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let trusting = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        // With and without a proxy's header ahead of the hello
        for header in [Vec::new(), proxy_header("203.0.113.7:5555", 1)] {
            let mut stream = connect(&server).await;
            stream.write_all(&header).await.unwrap();
            let name = ServerName::try_from("localhost").unwrap();
            let connector = tokio_rustls::TlsConnector::from(Arc::new(trusting.clone()));
            let mut stream = connector.connect(name, stream).await.unwrap();
            let (headers, _) = exchange(&mut stream, PING).await;
            assert!(headers.starts_with("HTTP/1.1 200 OK\r\n"), "{headers}");
            let (headers, _) = exchange(&mut stream, &post("/v1/join/1", "", &signed_offer())).await;
            assert!(headers.starts_with("HTTP/1.1 200 OK\r\n"), "{headers}");
        }
    }

    #[tokio::test]
    async fn sends_the_configured_headers_with_every_response() {
        let server = bind(NetherNetConfig { response_headers: supports_proxies(), ..config() }).await;
        for request in [
            PING.to_owned(),
            "GET / HTTP/1.1\r\nHost: a\r\n\r\n".to_owned(),
            post("/v1/join/1", "", "not an offer"),
            post("/v1/join/1", "", &"x".repeat(9000)),
        ] {
            let (headers, _) = exchange(&mut connect(&server).await, &request).await;
            assert_eq!(headers.matches("x-host-supports: proxy-protocol\r\n").count(), 1, "{headers}");
        }
    }

    #[test]
    fn refuses_headers_that_would_break_a_response() {
        let read = |name: &str, value: &str| ResponseHeaders::new(&[(name.to_owned(), value.to_owned())]);
        assert!(read("X Bad", "1").is_err());
        assert!(read("X-Good", "1\r\nX-Injected: 1").is_err());
        assert_eq!(read("content-LENGTH", "0").unwrap_err(), "Signaling sets the content-LENGTH header itself");
        assert!(read("Content-Encoding", "gzip").is_err());
        assert_eq!(read("X-Good", "1").unwrap().0["x-good"], "1");
    }

    #[tokio::test]
    async fn one_address_holds_only_so_many_connections() {
        let server = bind(config()).await;
        let mut held = Vec::new();
        for _ in 0..MAX_CONNECTIONS_PER_ADDRESS {
            let mut stream = connect(&server).await;
            exchange(&mut stream, PING).await;
            held.push(stream);
        }
        assert!(is_closed(connect(&server).await).await);

        // A place gets free with the connection that held it
        held.pop();
        let mut admitted = false;
        for _ in 0..100 {
            let mut stream = connect(&server).await;
            let _ = stream.write_all(PING.as_bytes()).await;
            if stream.read(&mut [0; 16]).await.is_ok_and(|read| read > 0) {
                admitted = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(admitted);
    }

    #[tokio::test]
    async fn a_proxy_holds_as_many_connections_as_it_likes() {
        let proxies = localhost().await;
        for config in [
            NetherNetConfig { forwarded_for_proxies: proxies.clone(), ..config() },
            NetherNetConfig { proxy_protocol_proxies: proxies.clone(), ..config() },
        ] {
            let server = bind(config).await;
            let mut held = Vec::new();
            for _ in 0..=MAX_CONNECTIONS_PER_ADDRESS {
                let mut stream = connect(&server).await;
                exchange(&mut stream, PING).await;
                held.push(stream);
            }
        }
    }

    #[tokio::test]
    async fn a_trusted_proxy_says_who_asks_in_x_forwarded_for() {
        let proxies = IpRangeSet::parse(&["127.0.0.0/8", "10.0.0.0/8"]).await;
        let (server, seen) = watched(NetherNetConfig { forwarded_for_proxies: proxies, ..config() }).await;
        let mut stream = connect(&server).await;
        let own = stream.local_addr().unwrap();
        for (forwarded, client) in [
            ("203.0.113.7", "203.0.113.7"),
            // The last is what the trusted proxy appended, and nothing left of it can be believed
            ("203.0.113.7, 198.51.100.2", "198.51.100.2"),
            ("not an address, 198.51.100.2", "198.51.100.2"),
            // Unless it is a trusted proxy as well
            ("203.0.113.7, 198.51.100.2, 10.1.2.3", "198.51.100.2"),
            ("10.0.0.9, 10.1.2.3", "10.0.0.9"),
            ("[2001:db8::1]", "2001:db8::1"),
            ("203.0.113.7, unknown", "127.0.0.1"),
            ("localhost", "127.0.0.1"),
            ("   ", "127.0.0.1"),
        ] {
            exchange(&mut stream, &format!("GET /v1/join HTTP/1.1\r\nX-Forwarded-For: {forwarded}\r\n\r\n")).await;
            let expected = SocketAddr::new(client.parse().unwrap(), own.port());
            assert_eq!(seen.lock().unwrap().pop(), Some(expected), "{forwarded}");
        }
    }

    #[tokio::test]
    async fn nobody_else_is_believed() {
        let elsewhere = || async { IpRangeSet::parse(&["10.0.0.0/8"]).await };
        // Trusted for a PROXY protocol header only, for no header, or not at all
        for config in [
            NetherNetConfig { proxy_protocol_proxies: localhost().await, ..config() },
            NetherNetConfig { forwarded_for_proxies: elsewhere().await, ..config() },
            config(),
        ] {
            let (server, seen) = watched(config).await;
            let mut stream = connect(&server).await;
            exchange(&mut stream, "GET /v1/join HTTP/1.1\r\nX-Forwarded-For: 203.0.113.7\r\n\r\n").await;
            assert_eq!(*seen.lock().unwrap(), [stream.local_addr().unwrap()]);
        }
        for config in [
            NetherNetConfig { proxy_protocol_proxies: elsewhere().await, ..config() },
            NetherNetConfig { forwarded_for_proxies: localhost().await, ..config() },
        ] {
            let (server, seen) = watched(config).await;
            let mut stream = connect(&server).await;
            stream.write_all(&proxy_header("203.0.113.7:5555", 1)).await.unwrap();
            stream.write_all(PING.as_bytes()).await.unwrap();
            let mut read = String::new();
            let _ = timeout(SOON, stream.read_to_string(&mut read)).await.unwrap();
            assert!(!read.contains("200 OK"), "{read}");
            assert!(seen.lock().unwrap().is_empty());
        }
    }

    #[tokio::test]
    async fn a_trusted_proxy_says_who_connects_in_a_proxy_header() {
        let config = NetherNetConfig { proxy_protocol_proxies: localhost().await, ..config() };
        let (server, seen) = watched(config).await;
        let mut stream = connect(&server).await;
        // Also when it arrives bit by bit
        let header = proxy_header("203.0.113.7:5555", 1);
        for part in header.chunks(9) {
            stream.write_all(part).await.unwrap();
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        exchange(&mut stream, PING).await;
        exchange(&mut stream, "GET /v1/join HTTP/1.1\r\nX-Forwarded-For: 198.51.100.1\r\n\r\n").await;
        let client: SocketAddr = "203.0.113.7:5555".parse().unwrap();
        assert_eq!(*seen.lock().unwrap(), [client, client]);

        let mut direct = connect(&server).await;
        exchange(&mut direct, PING).await;
        assert_eq!(seen.lock().unwrap()[2], direct.local_addr().unwrap());
    }

    #[tokio::test]
    async fn announces_the_address_a_client_typed_in() {
        async fn answer(server: &NetherNetListener, host: &str) -> String {
            let request = post("/v1/join/1", &format!("Host: {host}\r\n"), &signed_offer());
            exchange(&mut connect(server).await, &request).await.1
        }
        let free: SocketAddr = "0.0.0.0:0".parse().unwrap();
        let everywhere = || NetherNetConfig { signaling_address: free, webrtc_address: free, ..config() };

        // On a port of its own, signaling's outside port says nothing about media
        let server = bind(everywhere()).await;
        let typed = answer(&server, "11.22.33.44:19132").await;
        assert!(typed.contains(&format!(" 11.22.33.44 {} typ srflx", server.webrtc_port())), "{typed}");
        for host in ["play.example.test:19132", "127.0.0.1:19132"] {
            let answer = answer(&server, host).await;
            assert!(!answer.contains(" typ srflx"), "{host}: {answer}");
        }

        // One forward carries both when they share a port
        let mut tries = 0;
        let server = loop {
            tries += 1;
            assert!(tries < 100, "there is no port that is free for both");
            let shared = std::net::UdpSocket::bind("0.0.0.0:0").unwrap().local_addr().unwrap();
            // The listener of another test at 127.0.0.1 would answer instead of ours, which macOS binds anyway
            if TcpStream::connect(("127.0.0.1", shared.port())).await.is_ok() {
                continue;
            }
            let config = NetherNetConfig { signaling_address: shared, webrtc_address: shared, ..config() };
            // Something else can have the same port over TCP
            if let Ok(server) = NetherNetListener::bind(config).await {
                break server;
            }
        };
        let typed = answer(&server, "11.22.33.44:40000").await;
        assert!(typed.contains(" 11.22.33.44 40000 typ srflx"), "{typed}");

        // Behind a proxy it is the proxy's, and configured addresses are better than a guess
        let proxied = NetherNetConfig { forwarded_for_proxies: localhost().await, ..everywhere() };
        let configured = NetherNetConfig { advertised_addresses: vec!["10.0.0.5".to_owned()], ..everywhere() };
        for config in [proxied, configured] {
            let answer = answer(&bind(config).await, "11.22.33.44:19132").await;
            assert!(!answer.contains("11.22.33.44"), "{answer}");
        }
    }

    #[tokio::test]
    async fn announces_where_media_arrives_and_not_signaling() {
        let elsewhere = NetherNetConfig { signaling_address: "0.0.0.0:0".parse().unwrap(), ..config() };
        let server = bind(elsewhere).await;
        assert!(server.signaling_address().ip().is_unspecified());
        assert_eq!(server.advertised(), [SocketAddr::from(([127, 0, 0, 1], server.webrtc_port()))]);
    }

    /// Ported from: org/cloudburstmc/netty/util/http/HttpLoggingHandlerTest.java
    #[tokio::test]
    async fn addresses_stay_out_of_the_log_unless_allowed() {
        let address = "203.0.113.7:5555".parse().unwrap();
        let via = "127.0.0.1:1".parse().unwrap();
        let direct = SourcedAddress { address, source: AddressSource::Signaling, via: None };
        let proxied = SourcedAddress { address, source: AddressSource::SignalingProxyProtocol, via: Some(via) };
        assert_eq!(signaling(false).described(direct), "<IP address withheld>");
        assert_eq!(signaling(false).described(proxied), "<IP address withheld>");
        assert_eq!(signaling(true).described(direct), "203.0.113.7:5555");
        assert_eq!(signaling(true).described(proxied), "203.0.113.7:5555 via 127.0.0.1:1");
    }

    fn signaling(log_addresses: bool) -> Signaling {
        let (accepted, _) = tokio::sync::mpsc::channel(1);
        let answerer = Answerer {
            mux: UdpMux::bind("127.0.0.1:0".parse().unwrap(), IpRangeSet::default()).unwrap(),
            advertised: Vec::new(),
            discovered: Default::default(),
            prefer_proxied: false,
            identity: OperatorIdentity::generate("Test"),
            accepted,
            on_join_failed: Arc::new(|_| {}),
        };
        let settings = Settings {
            trust: Arc::new(AnyToken),
            status: config().status,
            https: None,
            response_headers: HeaderMap::new(),
            forwarded_for_proxies: IpRangeSet::default(),
            proxy_protocol_proxies: IpRangeSet::default(),
            throttle: None,
            on_join_throttled: Box::new(|_| {}),
            log_addresses: Box::new(move || log_addresses),
        };
        Signaling::new(answerer, settings)
    }

    #[tokio::test(start_paused = true)]
    async fn ends_a_connection_its_client_leaves_waiting() {
        let signaling = signaling(false);
        let client = || Client { peer: "127.0.0.1:1".parse().unwrap(), declared: None, port: 1, encrypted: false };

        // Each answer starts the wait anew
        let (mut asking, side) = tokio::io::duplex(1024);
        let started = tokio::time::Instant::now();
        let asks = async {
            for _ in 0..3 {
                tokio::time::sleep(Duration::from_secs(20)).await;
                exchange(&mut asking, PING).await;
            }
            asking.read_to_end(&mut Vec::new()).await.unwrap()
        };
        let ((), left) = tokio::join!(signaling.serve_http(side, client()), asks);
        assert_eq!((left, started.elapsed().as_secs()), (0, 90));

        // Neither does a client get far that reads none
        let (mut asking, side) = tokio::io::duplex(1024);
        let started = tokio::time::Instant::now();
        let asks = async {
            let mut asked = 0;
            while asking.write_all(PING.as_bytes()).await.is_ok() {
                asked += 1;
            }
            asked
        };
        let ((), asked) = tokio::join!(signaling.serve_http(side, client()), asks);
        assert_eq!(started.elapsed().as_secs(), 30);
        assert!(asked < 2000, "{asked}");
    }
}
