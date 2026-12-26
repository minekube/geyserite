//! The connection to the Java server
//!
//! Ported from: org/geysermc/geyser/session/DownstreamSession.java
//! Ported from: org/geysermc/mcprotocollib/network/session/NetworkSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/DownstreamSession.java
//!
//! [`DownstreamSession`] queues packets for a task that writes them, so sending never waits.
//! [`DownstreamReader`] belongs to the task that handles the packets of the server.

use std::cell::Cell;
use std::future::{poll_fn, Future};
use std::io;
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::ready;
use std::time::{Duration, Instant};

use bedrock_protocol_rs::network::Traffic;
use bytes::{BufMut, BytesMut};
use geyserite_protocol_java::codec::{count_frames, frame_size, PacketCodec};
use geyserite_protocol_java::crypt::ConnectionSettings;
use geyserite_protocol_java::packet::{OutboundDiagnosticKind, RawPacket};
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packets::serverbound::ServerboundChatCommandSignedPacket;
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::{JavaProtocolError, ProtocolState};
use parking_lot::ReentrantMutex;
use tokio::io::{AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::{watch, Semaphore, SemaphorePermit};

/// How long connecting may take, and how long the server may be silent
const TIMEOUT: Duration = Duration::from_secs(30);

/// The buffer for what the server sends, unless a packet is larger
const BUFFER: usize = 4096;

/// What waits at the server follows within a second, whatever the distance, and it is more than that
const QUIET_TIME: Duration = Duration::from_secs(1);
const QUIET_BYTES: usize = 64 * 1024;
/// After a pause of this length, what came before tells nothing. Shorter ones don't matter, however many there are. What
/// waits at the server is read right after them, so it counts, and time in which we listen only passes without data.
const LONG_PAUSE: Duration = Duration::from_millis(500);

/// How many packets, and how many bytes, may wait for the server before whoever makes us send more has to wait
const MAX_QUEUED: usize = 4096;
const MAX_QUEUED_BYTES: usize = 1024 * 1024;

/// A packet that is larger than this is only decompressed after the one of another player is done. The largest
/// have 8 MiB, which is too much for everybody at the same time. Normal packets are smaller and never wait.
const LARGE_PACKET: usize = 1024 * 1024;

/// Who has a large packet
static LARGE_PACKETS: Semaphore = Semaphore::const_new(1);

/// How long to wait for that. A server can keep it by giving its own player much to do, which must not stop others.
const LARGE_PACKET_TIMEOUT: Duration = Duration::from_secs(10);

/// For tests that need it for themselves, as they run at the same time
#[cfg(test)]
pub(crate) static LARGE_PACKETS_IN_TESTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// How long a server has to read the rest after the player left
const LAST_PACKETS: Duration = Duration::from_secs(5);

/// The message that tells the server where the player really connects from.
///
/// Ported from: `NettyHelper.initializeHAProxySupport`, which sends version 2 of the PROXY protocol
pub fn proxy_protocol_header(source: SocketAddr, destination: SocketAddr) -> Vec<u8> {
    const SIGNATURE: [u8; 12] = *b"\r\n\r\n\0\r\nQUIT\n";
    const VERSION_2_PROXY: u8 = 0x21;
    const TCP4: u8 = 0x11;
    const TCP6: u8 = 0x21;

    let mut header = SIGNATURE.to_vec();
    header.put_u8(VERSION_2_PROXY);
    match (source, destination) {
        (SocketAddr::V4(source), destination) => {
            // An address of the other family can't be told, like Java it is left empty then
            let (ip, port) = match destination {
                SocketAddr::V4(destination) => (destination.ip().octets(), destination.port()),
                SocketAddr::V6(_) => ([0; 4], 0),
            };
            header.put_u8(TCP4);
            header.put_u16(12);
            header.extend(source.ip().octets());
            header.extend(ip);
            header.put_u16(source.port());
            header.put_u16(port);
        }
        (SocketAddr::V6(source), destination) => {
            let (ip, port) = match destination {
                SocketAddr::V6(destination) => (destination.ip().octets(), destination.port()),
                SocketAddr::V4(_) => ([0; 16], 0),
            };
            header.put_u8(TCP6);
            header.put_u16(36);
            header.extend(source.ip().octets());
            header.extend(ip);
            header.put_u16(source.port());
            header.put_u16(port);
        }
    }
    header
}

/// Lifecycle events derive exclusively from local, fixed queue metadata, never from a wire ID
/// whose meaning can change by protocol state.
fn lifecycle_event_after_dequeue(
    diagnostic_kind: OutboundDiagnosticKind,
) -> Option<crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent> {
    (diagnostic_kind == OutboundDiagnosticKind::JavaChatCommand).then_some(
        crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::JavaChatCommandQueued,
    )
}

/// A write failure must never produce a successful-write lifecycle event.
fn lifecycle_event_after_write(
    diagnostic_kind: OutboundDiagnosticKind,
    write_succeeded: bool,
) -> Option<crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent> {
    (write_succeeded && diagnostic_kind == OutboundDiagnosticKind::JavaChatCommand).then_some(
        crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::JavaChatCommandWritten,
    )
}

/// How much the kernel may keep for us of what the server sent, if that isn't up to the kernel. It starts with 128 KiB
/// and gets up to 6 MiB for a connection that was read fast, as when a player joins. That counts for the limit of a
/// container as long as we don't read. Linux takes twice of what it is told, so this is 256 KiB there.
///
/// A smaller buffer makes a server that is far away slower: these are about 5 MB a second if there and back takes
/// 50 ms. So everybody without such a limit keeps what the kernel does, as in Java.
fn receive_buffer(memory_limit: Option<u64>) -> Option<u32> {
    const SMALL: u64 = 512 * 1024 * 1024;
    memory_limit.filter(|limit| *limit <= SMALL).map(|_| 128 * 1024)
}

async fn open(address: SocketAddr, receive_buffer: Option<u32>) -> io::Result<TcpStream> {
    let Some(size) = receive_buffer else { return TcpStream::connect(address).await };
    let socket = if address.is_ipv4() { TcpSocket::new_v4()? } else { TcpSocket::new_v6()? };
    // Has to be known before the connection is made, as both sides agree on the scale of the window then
    socket.set_recv_buffer_size(size)?;
    socket.connect(address).await
}

/// Packets are written together until they have this many bytes
const WRITTEN_TOGETHER: usize = 64 * 1024;

/// What waits for the server, which the channel can't tell
#[derive(Default)]
struct Queued {
    packets: AtomicUsize,
    bytes: AtomicUsize,
    /// What went over the connection so far
    traffic: Traffic,
}

/// What the writing task does, in the order it was asked to
enum Outgoing {
    /// Can bring settings for everything that is sent after it
    Packet(RawPacket),
    Close,
}

/// Writes the packets until the connection is closed, which happens after the last one was written.
/// A server that reads nothing anymore can't keep it open.
async fn write_until_closed(
    outgoing: small_queue::Receiver<Outgoing>,
    mut writer: OwnedWriteHalf,
    queued: Arc<Queued>,
    mut connected: watch::Receiver<bool>,
) {
    let given_up = async {
        // An error means that nobody has the connection anymore
        let _ = connected.wait_for(|connected| !connected).await;
        tokio::time::sleep(LAST_PACKETS).await;
    };
    tokio::select! {
        () = write_packets(outgoing, &mut writer, queued) => { let _ = writer.shutdown().await; }
        () = given_up => {}
    }
}

async fn write_packets(
    mut outgoing: small_queue::Receiver<Outgoing>,
    writer: &mut (impl AsyncWrite + Unpin),
    queued: Arc<Queued>,
) {
    let mut codec = PacketCodec::new();
    let mut is_open = true;
    while is_open {
        // What is there already is written together, which needs one system call. Nothing waits for more.
        let mut next = outgoing.recv().await;
        is_open = next.is_some();
        let mut encoded = BytesMut::new();
        let mut size = 0;
        let mut after_write = Vec::new();
        while let Some(message) = next {
            queued.packets.fetch_sub(1, Ordering::Relaxed);
            let Outgoing::Packet(packet) = message else {
                is_open = false;
                break;
            };
            size += queued_size(&packet);
            if let Some(event) = lifecycle_event_after_dequeue(packet.diagnostic_kind()) {
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(event);
            }
            let start = encoded.len();
            match codec.encode_to(&packet, &mut encoded) {
                Ok(()) => {
                    queued.traffic.sent.add(encoded.len() - start, framed_size(&packet), 1);
                    log_java_send_diagnostic(packet.id, packet.data.len(), encoded.len() - start);
                    after_write.extend(lifecycle_event_after_write(packet.diagnostic_kind(), true));
                }
                Err(error) => tracing::error!("Failed to encode a Java packet: {error}"),
            }
            next = if encoded.len() < WRITTEN_TOGETHER { outgoing.try_recv().ok() } else { None };
        }
        // The reader notices as well that the connection is gone, and ends the session
        if let Err(error) = writer.write_all(&encoded).await {
            tracing::debug!("Failed to write to the Java server: {error}");
            break;
        }
        queued.bytes.fetch_sub(size, Ordering::Relaxed);
        for event in after_write {
            crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(event);
        }
    }
}

/// How many bytes a packet has with its length if it isn't compressed, for the statistics
fn framed_size(packet: &RawPacket) -> usize {
    let var_int_size = |value: usize| (usize::BITS - (value | 1).leading_zeros()).div_ceil(7) as usize;
    let size = var_int_size(packet.id as usize) + packet.data.len();
    var_int_size(size) + size
}

/// What a packet needs while it waits. Tiny ones would cost nothing without the constant.
fn queued_size(packet: &RawPacket) -> usize {
    packet.data.len() + 128
}

/// Packet bytes can contain arbitrary player identity and are never diagnostic output.
/// This is deliberately independent of the address-logging setting.
pub(crate) fn log_java_send_diagnostic(packet_id: i32, data_len: usize, encoded_len: usize) {
    tracing::debug!(
        "[JAVA SEND] PacketID={} (0x{:02X}) DataLen={} EncodedLen={} Payload=redacted",
        packet_id,
        packet_id,
        data_len,
        encoded_len
    );
}

/// Whether the server may only compress packets that are as big as it said, `false` by default. Java
/// Geyser has the system property `Geyser.ValidateDecompression` for it.
const VALIDATE_DECOMPRESSION: &str = "GEYSER_VALIDATE_DECOMPRESSION";

fn reading_codec(validate: Option<String>) -> PacketCodec {
    PacketCodec::new().validate_decompression(validate.is_some_and(|value| value.eq_ignore_ascii_case("true")))
}

/// Why no more packets come from the server
#[derive(Debug)]
pub enum ReadError {
    /// The session was closed on this side
    Closed,
    /// The server closed the connection
    EndOfStream,
    /// The server didn't send anything for too long
    TimedOut,
    Failed(String),
}

/// Finds out whether something waits at the server because of us. One moment without data doesn't tell, as what
/// waits there first has to hear that there is room again.
pub(crate) struct CaughtUp {
    last: Instant,
    /// When we began to listen, or stopped
    since: Instant,
    /// For how long we listened, and what came, since the last time we looked
    listened: Duration,
    received: usize,
}

impl CaughtUp {
    pub(crate) fn new(now: Instant) -> Self {
        Self { last: now, since: now, listened: Duration::ZERO, received: 0 }
    }

    /// We listen from now on. Many short pauses must not start this over, or who is busy for a moment in every tick
    /// would never be known to have caught up.
    pub(crate) fn begin(&mut self, now: Instant) {
        if now - self.since >= LONG_PAUSE {
            self.start_over();
        }
        self.since = now;
    }

    /// We don't listen anymore
    pub(crate) fn stop(&mut self, now: Instant) {
        self.listened += now - self.since;
        self.since = now;
    }

    /// So many bytes came while we listened
    pub(crate) fn received(&mut self, bytes: usize, now: Instant) {
        if self.listened >= QUIET_TIME {
            if self.received < QUIET_BYTES {
                self.last = now;
            }
            self.start_over();
        }
        self.received += bytes;
    }

    fn start_over(&mut self) {
        self.listened = Duration::ZERO;
        self.received = 0;
    }

    /// When nothing waited at the server, the last time
    pub(crate) fn last(&self) -> Instant {
        self.last
    }
}

/// As long as this is there, we listen to the server. Reading can be cancelled, by an extension for example.
struct Listening<'a>(&'a mut CaughtUp);

impl<'a> Listening<'a> {
    fn new(caught_up: &'a mut CaughtUp) -> Self {
        caught_up.begin(Instant::now());
        Self(caught_up)
    }
}

impl Drop for Listening<'_> {
    fn drop(&mut self) {
        self.0.stop(Instant::now());
    }
}

/// Waits for something to read, and only then makes room for it
async fn receive(reader: &mut OwnedReadHalf, buffer: &mut BytesMut) -> io::Result<usize> {
    poll_fn(|cx| {
        ready!(reader.as_ref().poll_read_ready(cx))?;
        if buffer.capacity() == 0 {
            buffer.reserve(BUFFER);
        }
        let read = pin!(reader.read_buf(buffer)).poll(cx);
        // After a read that left no room tokio doesn't know yet that nothing more is there
        if read.is_pending() && buffer.is_empty() {
            *buffer = BytesMut::new();
        }
        read
    })
    .await
}

/// Reads the packets of the Java server
pub struct DownstreamReader {
    reader: OwnedReadHalf,
    codec: PacketCodec,
    /// Without any room as long as nothing comes
    buffer: BytesMut,
    connected: watch::Receiver<bool>,
    caught_up: CaughtUp,
    /// Kept while somebody has the large packet that was read last
    large_packet: Option<SemaphorePermit<'static>>,
    /// What is wrong with a packet that came after those that were read
    broken: Option<ReadError>,
    queued: Arc<Queued>,
}

impl DownstreamReader {
    /// When nothing waited at the server because of us, the last time
    pub(crate) fn caught_up(&self) -> Instant {
        self.caught_up.last()
    }

    /// Waits for the next packet of the server. Whoever calls this is done with the one before.
    pub async fn read(&mut self) -> Result<RawPacket, ReadError> {
        self.let_others_go_on();
        if let Some(error) = self.broken.take() {
            return Err(error);
        }
        loop {
            if !*self.connected.borrow() {
                return Err(ReadError::Closed);
            }
            let size = self.codec.next_packet_size(&self.buffer);
            if self.large_packet.is_none() && size.is_some_and(|size| size > LARGE_PACKET) {
                self.large_packet = tokio::select! {
                    permit = tokio::time::timeout(LARGE_PACKET_TIMEOUT, LARGE_PACKETS.acquire()) => {
                        permit.ok().and_then(Result::ok)
                    }
                    _ = self.connected.wait_for(|connected| !connected) => return Err(ReadError::Closed),
                };
            }
            match self.codec.decode(&mut self.buffer) {
                Ok(Some(packet)) => return Ok(self.count(packet)),
                Ok(None) => {}
                Err(error) => return Err(ReadError::Failed(error.to_string())),
            }
            if self.buffer.is_empty() {
                // Most players wait most of the time, and it could be as big as the largest packet, like a chunk
                self.buffer = BytesMut::new();
            }
            // Without this it would double until the packet fits
            let size = frame_size(&self.buffer).map_err(|error| ReadError::Failed(error.to_string()))?;
            if let Some(size) = size.filter(|size| *size > self.buffer.capacity()) {
                self.buffer.reserve(size.max(BUFFER) - self.buffer.len());
            }
            let encrypted_from = self.buffer.len();
            let listening = Listening::new(&mut self.caught_up);
            let read = tokio::select! {
                read = tokio::time::timeout(TIMEOUT, receive(&mut self.reader, &mut self.buffer)) => read,
                _ = self.connected.wait_for(|connected| !connected) => return Err(ReadError::Closed),
            };
            drop(listening);
            match read {
                Err(_) => return Err(ReadError::TimedOut),
                Ok(Ok(0)) => return Err(ReadError::EndOfStream),
                Ok(Ok(size)) => {
                    self.queued.traffic.received.add(size, 0, 0);
                    self.caught_up.received(size, Instant::now());
                    self.codec.decrypt_in_place(&mut self.buffer[encrypted_from..]);
                }
                Ok(Err(error)) => return Err(ReadError::Failed(error.to_string())),
            }
        }
    }

    /// About how many packets arrived already as a whole, at most `most`, and no more once they have so many bytes
    pub fn count_waiting(&self, most: usize, bytes: usize) -> usize {
        count_frames(&self.buffer, most, bytes)
    }

    /// The next packet if all of it arrived already, unless it or the one before is a large one. The settings of
    /// the connection must not change with the packet before.
    pub fn read_waiting(&mut self) -> Option<RawPacket> {
        let size = self.codec.next_packet_size(&self.buffer)?;
        if self.large_packet.is_some() || size > LARGE_PACKET || self.broken.is_some() || !*self.connected.borrow() {
            return None;
        }
        let packet = self.codec.decode(&mut self.buffer).unwrap_or_else(|error| {
            self.broken = Some(ReadError::Failed(error.to_string()));
            None
        });
        packet.map(|packet| self.count(packet))
    }

    /// Only for the statistics
    fn count(&self, packet: RawPacket) -> RawPacket {
        self.queued.traffic.received.add(0, framed_size(&packet), 1);
        packet
    }

    /// Expects the settings in everything that comes after the packet read last
    pub fn apply(&mut self, settings: &ConnectionSettings) {
        self.codec.apply(settings);
        if settings.encryption.is_some() {
            self.codec.decrypt_in_place(&mut self.buffer);
        }
    }

    /// Lets others have a large packet. To be called before anything that can wait for more than the event loop of
    /// the player: everybody else with a large packet waits for this.
    pub fn let_others_go_on(&mut self) {
        self.large_packet = None;
    }

    /// Whether nobody else can have a large packet right now
    pub(crate) fn has_large_packet(&self) -> bool {
        self.large_packet.is_some()
    }

    /// Tells whether the connection is encrypted and compressed
    pub fn codec(&self) -> &PacketCodec {
        &self.codec
    }
}

/// Sends packets to the Java server. Clones are the same connection.
///
/// Ported from: `DownstreamSession`
#[derive(Clone)]
pub struct DownstreamSession {
    outgoing: small_queue::Sender<Outgoing>,
    queued: Arc<Queued>,
    connected: Arc<watch::Sender<bool>>,
    state: Arc<ReentrantMutex<Cell<ProtocolState>>>,
    /// The session whose packets are captured
    #[cfg(feature = "packet-capture")]
    session_ref: std::sync::Weak<crate::session::GeyserSession>,
}

impl DownstreamSession {
    /// Connects to a Java server. The preamble is written before any packet.
    pub async fn connect(address: SocketAddr, preamble: Option<Vec<u8>>) -> io::Result<(Self, DownstreamReader)> {
        let connecting = async {
            let mut stream = open(address, receive_buffer(crate::memory::limit())).await?;
            stream.set_nodelay(true)?;
            if let Some(preamble) = preamble {
                stream.write_all(&preamble).await?;
            }
            Ok::<_, io::Error>(stream)
        };
        let stream = tokio::time::timeout(TIMEOUT, connecting)
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
        let (reader, writer) = stream.into_split();
        let (outgoing, packets) = small_queue::unbounded();
        let (session, connected) = Self::new(outgoing);
        tokio::spawn(write_until_closed(packets, writer, session.queued.clone(), connected.clone()));
        let reader = DownstreamReader {
            reader,
            codec: reading_codec(std::env::var(VALIDATE_DECOMPRESSION).ok()),
            buffer: BytesMut::new(),
            large_packet: None,
            broken: None,
            queued: session.queued.clone(),
            connected,
            caught_up: CaughtUp::new(Instant::now()),
        };
        Ok((session, reader))
    }

    fn new(outgoing: small_queue::Sender<Outgoing>) -> (Self, watch::Receiver<bool>) {
        let (connected, receiver) = watch::channel(true);
        let session = Self {
            outgoing,
            queued: Arc::default(),
            connected: Arc::new(connected),
            state: Arc::default(),
            #[cfg(feature = "packet-capture")]
            session_ref: std::sync::Weak::new(),
        };
        (session, receiver)
    }

    /// Captures the packets for this session
    #[cfg(feature = "packet-capture")]
    pub fn capture_for(&mut self, session: std::sync::Weak<crate::session::GeyserSession>) {
        self.session_ref = session;
    }

    /// Queues a packet. Its settings are for everything that is queued after it.
    pub fn send_packet(&self, packet: &RawPacket) -> Result<(), JavaProtocolError> {
        #[cfg(feature = "packet-capture")]
        if let Some(session) = self.session_ref.upgrade() {
            if let Some(recorder) = session.packet_recorder() {
                recorder.record_java_egress(
                    packet.id as u32,
                    &format!("JavaPacket_{:#x}", packet.id),
                    &format!("{:?}", self.state_sync()),
                    &packet.data,
                );
            }
        }
        if self.is_closed() {
            return Err(JavaProtocolError::ConnectionClosed);
        }
        self.queued.packets.fetch_add(1, Ordering::Relaxed);
        self.queued.bytes.fetch_add(queued_size(packet), Ordering::Relaxed);
        self.outgoing.send(Outgoing::Packet(packet.clone())).map_err(|_| JavaProtocolError::ConnectionClosed)
    }

    /// What went over the connection so far
    pub fn traffic(&self) -> &Traffic {
        &self.queued.traffic
    }

    /// Whether everything was written that ever will be, as the connection is closed
    pub fn is_written(&self) -> bool {
        self.outgoing.is_closed()
    }

    /// How many packets wait to be sent
    pub fn queued(&self) -> usize {
        self.queued.packets.load(Ordering::Relaxed)
    }

    /// How many bytes these packets need
    pub fn queued_bytes(&self) -> usize {
        self.queued.bytes.load(Ordering::Relaxed)
    }

    /// Whether so much waits for the server that nothing should make us send more. Not if nobody writes anymore.
    pub fn is_behind(&self) -> bool {
        (self.queued() > MAX_QUEUED || self.queued_bytes() > MAX_QUEUED_BYTES)
            && !self.is_closed()
            && !self.outgoing.is_closed()
    }

    /// Waits until the server has read enough, as we answer some of its packets. A server that doesn't read for as
    /// long as it may be silent is gone.
    pub async fn wait_for_server(&self) -> Result<(), ReadError> {
        // This is asked for every packet, and a timer isn't free
        if !self.is_behind() {
            return Ok(());
        }
        let behind = async {
            while self.is_behind() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(TIMEOUT, behind).await.map_err(|_| ReadError::TimedOut)
    }

    /// Closes the connection after everything queued was written. Returns whether it was open.
    pub fn close(&self) -> bool {
        let was_open = self.connected.send_replace(false);
        if was_open {
            self.queued.packets.fetch_add(1, Ordering::Relaxed);
            let _ = self.outgoing.send(Outgoing::Close);
        }
        was_open
    }

    /// Ported from: `DownstreamSession.isClosed`
    pub fn is_closed(&self) -> bool {
        !*self.connected.borrow()
    }

    /// Waits until the connection is closed on this side
    pub async fn closed(&self) {
        // It can't fail, as this has the sender
        let _ = self.connected.subscribe().wait_for(|connected| !connected).await;
    }

    pub fn state_sync(&self) -> ProtocolState {
        self.state.lock().get()
    }

    pub fn set_state_sync(&self, state: ProtocolState) {
        self.state.lock().set(state);
    }

    /// Runs something while no other thread can change the state. Otherwise a packet could get its id in
    /// one state, and come after the packet that ends it.
    pub fn in_state<T>(&self, run: impl FnOnce(ProtocolState) -> T) -> T {
        let state = self.state.lock();
        run(state.get())
    }

    /// Queues a packet with the id it has in the current state
    pub fn send<P: MinecraftPacket + 'static>(&self, packet: &P) -> Result<(), JavaProtocolError> {
        self.in_state(|_| self.send_packet(&self.encode(packet)?))
    }

    /// Writes a chat command, which the diagnostics follow until it is sent
    pub fn encode_command(&self, packet: &ServerboundChatCommandSignedPacket) -> Result<RawPacket, JavaProtocolError> {
        Ok(self.encode(packet)?.with_java_chat_command_diagnostic())
    }

    fn encode<P: MinecraftPacket + 'static>(&self, packet: &P) -> Result<RawPacket, JavaProtocolError> {
        let state = self.state_sync();
        let id = MINECRAFT_CODEC.get_registry(state).and_then(|registry| registry.get_serverbound_id::<P>()).ok_or_else(
            || JavaProtocolError::Protocol(format!("{} doesn't exist in {state:?}", std::any::type_name::<P>())),
        )?;
        let mut data = BytesMut::new();
        packet.serialize(&mut data);
        Ok(RawPacket::new(id, data.freeze()))
    }
}

#[cfg(test)]
impl DownstreamSession {
    /// A connection whose packets stay in the queue until somebody takes them
    pub(crate) async fn with_queue() -> (Self, DownstreamReader, impl FnMut() -> Vec<RawPacket>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (_, mut reader) = Self::connect(listener.local_addr().unwrap(), None).await.unwrap();
        let (outgoing, mut queue) = small_queue::unbounded();
        let (session, connected) = Self::new(outgoing);
        reader.connected = connected;
        let take = move || {
            let packets = std::iter::from_fn(|| queue.try_recv().ok());
            packets.filter_map(|next| if let Outgoing::Packet(packet) = next { Some(packet) } else { None }).collect()
        };
        (session, reader, take)
    }
}

#[cfg(test)]
mod tests {
    use std::pin::Pin;
    use std::task::{Context, Poll};

    use super::*;
    use crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent;
    use bytes::Bytes;
    use geyserite_protocol_java::crypt::Encryption;
    use geyserite_protocol_java::packets::serverbound::{
        ServerboundChatCommandPacket, ServerboundKeepAlivePacket, ServerboundSelectKnownPacksPacket,
    };
    use tokio::net::TcpListener;

    fn address(address: &str) -> SocketAddr {
        address.parse().unwrap()
    }

    #[test]
    fn tells_the_server_where_the_player_connects_from() {
        let mut expected = b"\r\n\r\n\0\r\nQUIT\n\x21\x11\0\x0c".to_vec();
        expected.extend([198, 51, 100, 9, 127, 0, 0, 1]);
        expected.extend(19132u16.to_be_bytes());
        expected.extend(25565u16.to_be_bytes());
        assert_eq!(proxy_protocol_header(address("198.51.100.9:19132"), address("127.0.0.1:25565")), expected);

        let header = proxy_protocol_header(address("[2001:db8::9]:19132"), address("[::1]:25565"));
        assert_eq!(header[12..16], [0x21, 0x21, 0, 36]);
        assert_eq!(header[16..20], [0x20, 0x01, 0x0d, 0xb8]);
        assert_eq!(header[47], 1);
        assert_eq!(header.len(), 16 + 36);
    }

    #[test]
    fn a_server_of_another_address_family_is_left_empty() {
        let header = proxy_protocol_header(address("[2001:db8::9]:19132"), address("127.0.0.1:25565"));
        assert_eq!(header[32..48], [0; 16]);
        assert_eq!(header[48..], [0x4a, 0xbc, 0, 0]);

        let header = proxy_protocol_header(address("198.51.100.9:19132"), address("[::1]:25565"));
        assert_eq!(header[20..], [0, 0, 0, 0, 0x4a, 0xbc, 0, 0]);
    }

    async fn connected() -> (DownstreamSession, DownstreamReader, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (session, reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
        (session, reader, listener.accept().await.unwrap().0)
    }

    /// Remembers what each call of the system would have got
    struct Writes(Vec<Vec<u8>>);

    impl AsyncWrite for Writes {
        fn poll_write(mut self: Pin<&mut Self>, _: &mut Context<'_>, data: &[u8]) -> Poll<std::io::Result<usize>> {
            self.0.push(data.to_vec());
            Poll::Ready(Ok(data.len()))
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn packets_that_wait_are_written_together() {
        let (settings, _) = encryption();
        let large = RawPacket::new(9, vec![7; WRITTEN_TOGETHER].into());
        let small = [packet(1, &[1, 2]), packet(2, &[3]).with_settings_after(settings), packet(3, &[4; 300])];
        for (packets, writes) in [
            (small.to_vec(), 1),
            // The one that gets above the limit is still in it
            ([&small[..], &[large.clone(), large], &small].concat(), 3),
        ] {
            let mut codec = PacketCodec::new();
            let each: Vec<_> = packets.iter().map(|packet| codec.encode(packet).unwrap()).collect();

            let (sender, receiver) = small_queue::unbounded();
            let queued = Arc::new(Queued::default());
            queued.packets.store(packets.len() + 1, Ordering::Relaxed);
            queued.bytes.store(packets.iter().map(queued_size).sum(), Ordering::Relaxed);
            for packet in packets {
                assert!(sender.send(Outgoing::Packet(packet)).is_ok());
            }
            assert!(sender.send(Outgoing::Close).is_ok());
            // Nothing is written after the end
            assert!(sender.send(Outgoing::Packet(packet(4, &[5]))).is_ok());
            let mut written = Writes(Vec::new());
            write_packets(receiver, &mut written, queued.clone()).await;
            assert_eq!(written.0.len(), writes);
            assert!(written.0.concat() == each.concat());
            assert_eq!((queued.packets.load(Ordering::Relaxed), queued.bytes.load(Ordering::Relaxed)), (0, 0));
        }
    }

    fn packet(id: i32, data: &'static [u8]) -> RawPacket {
        RawPacket::new(id, Bytes::from_static(data))
    }

    /// The settings of the player and those of the server, which are the other way around
    fn encryption() -> (ConnectionSettings, ConnectionSettings) {
        let player = Encryption { in_key: [1; 16], out_key: [2; 16], in_iv: [3; 16], out_iv: [4; 16] };
        let server = Encryption { in_key: [2; 16], out_key: [1; 16], in_iv: [4; 16], out_iv: [3; 16] };
        let settings = |encryption| ConnectionSettings { encryption: Some(encryption), compression: None };
        (settings(player), settings(server))
    }

    #[test]
    fn who_only_pauses_for_moments_can_catch_up() {
        let start = Instant::now();
        let caught_up = |pause: Duration, bytes: usize| {
            let mut caught_up = CaughtUp::new(start);
            let mut now = start;
            for _ in 0..30 {
                caught_up.begin(now);
                now += QUIET_TIME / 10;
                caught_up.stop(now);
                caught_up.received(bytes, now);
                now += pause;
            }
            caught_up.last() > start
        };
        // However much time they take together
        for pause in [Duration::from_millis(1), QUIET_TIME / 10, LONG_PAUSE - Duration::from_millis(1)] {
            assert!(caught_up(pause, 100), "{pause:?}");
            // As much as is read then can have waited at the server
            assert!(!caught_up(pause, QUIET_BYTES / 5), "{pause:?}");
        }
        assert!(!caught_up(LONG_PAUSE, 100));
    }

    #[tokio::test]
    async fn knows_when_nothing_waits_at_the_server() {
        let (_session, mut reader, mut server) = connected().await;
        let mut codec = PacketCodec::new();
        let small = codec.encode(&packet(1, b"a")).unwrap();
        let start = reader.caught_up();
        let sending = async {
            loop {
                server.write_all(&small).await.unwrap();
                tokio::time::sleep(QUIET_TIME / 10).await;
            }
        };
        let reading = async {
            // Takes longer if a busy machine pauses us
            while reader.caught_up() == start {
                // An extension can send something meanwhile
                let _ = tokio::time::timeout(QUIET_TIME / 40, reader.read()).await;
            }
        };
        tokio::select! {
            () = sending => {}
            read = tokio::time::timeout(QUIET_TIME * 20, reading) => read.unwrap(),
        }
        let last = reader.caught_up();
        assert!(last >= start + QUIET_TIME, "{:?}", last - start);
    }

    #[tokio::test]
    async fn a_pause_is_no_listening() {
        let small = PacketCodec::new().encode(&packet(1, b"a")).unwrap();
        for is_cancelled in [true, false] {
            let (_session, mut reader, mut server) = connected().await;
            let start = reader.caught_up();
            if is_cancelled {
                // An extension sends something in place of the server
                assert!(tokio::time::timeout(Duration::from_millis(1), reader.read()).await.is_err());
            } else {
                // Almost long enough
                let sending = async {
                    tokio::time::sleep(QUIET_TIME * 4 / 5).await;
                    server.write_all(&small).await.unwrap();
                };
                let (read, ()) = tokio::join!(reader.read(), sending);
                read.unwrap();
            }
            // Whatever we do with the packet, it may wait for the client
            tokio::time::sleep(QUIET_TIME).await;
            assert!(tokio::time::timeout(QUIET_TIME * 3 / 10, reader.read()).await.is_err());
            server.write_all(&small).await.unwrap();
            reader.read().await.unwrap();
            assert_eq!(reader.caught_up(), start, "{is_cancelled}");
        }
    }

    #[tokio::test]
    async fn compression_and_encryption_start_after_the_packet_with_the_settings() {
        let (session, mut reader, mut server) = connected().await;
        let (player_settings, server_settings) = encryption();
        let compression = ConnectionSettings { encryption: None, compression: Some(4) };
        session.send_packet(&packet(1, b"key").with_settings_after(player_settings)).unwrap();
        session.send_packet(&packet(2, b"encrypted").with_settings_after(compression.clone())).unwrap();
        session.send_packet(&packet(3, b"compressed too")).unwrap();
        assert!(session.close());

        let mut received = BytesMut::new();
        while server.read_buf(&mut received).await.unwrap() > 0 {}
        let mut codec = PacketCodec::new();
        assert_eq!(codec.decode(&mut received).unwrap().unwrap().id, 1);
        codec.apply(&server_settings);
        codec.decrypt_in_place(&mut received);
        assert_eq!(codec.decode(&mut received).unwrap().unwrap().data, b"encrypted"[..]);
        codec.apply(&compression);
        assert_eq!(codec.decode(&mut received).unwrap().unwrap().data, b"compressed too"[..]);
        assert!(received.is_empty());

        assert!(!session.close());
        assert!(session.send_packet(&packet(4, b"late")).is_err());
        assert!(matches!(reader.read().await, Err(ReadError::Closed)));
    }

    #[test]
    fn packets_below_the_threshold_are_checked_on_request() {
        let mut server = PacketCodec::new();
        server.enable_compression(0);
        let sent = server.encode(&packet(1, b"small")).unwrap();
        for (value, accepted) in [(None, true), (Some("false"), true), (Some("True"), false)] {
            let mut codec = reading_codec(value.map(str::to_owned));
            codec.enable_compression(256);
            assert_eq!(codec.decode(&mut BytesMut::from(&sent[..])).is_ok(), accepted, "{value:?}");
        }
    }

    #[tokio::test]
    async fn only_one_player_has_a_large_packet() {
        async fn next(reader: &mut DownstreamReader) -> Option<usize> {
            let read = tokio::time::timeout(Duration::from_millis(100), reader.read()).await;
            read.ok().map(|packet| packet.unwrap().data.len())
        }
        const SIZE: usize = 5_000_000;
        let _alone = LARGE_PACKETS_IN_TESTS.lock().await;
        let compression = ConnectionSettings { encryption: None, compression: Some(256) };
        let mut players = Vec::new();
        for _ in 0..3 {
            let (session, mut reader, mut server) = connected().await;
            let mut codec = PacketCodec::new();
            codec.apply(&compression);
            reader.apply(&compression);
            for size in [10, SIZE, 20] {
                server.write_all(&codec.encode(&RawPacket::new(1, vec![0; size].into())).unwrap()).await.unwrap();
            }
            players.push((session, reader, server));
        }
        let [(_a, a, _), (_b, b, _), (c_session, c, _)] = &mut players[..] else { unreachable!() };
        // Normal ones wait for nobody, also while somebody has a large one
        assert_eq!(next(a).await, Some(10));
        assert_eq!(next(a).await, Some(SIZE));
        assert_eq!(next(b).await, Some(10));
        assert_eq!(next(b).await, None);
        assert_eq!(next(c).await, Some(10));
        // It is done with it once it reads on
        assert_eq!(next(a).await, Some(20));
        assert_eq!(next(b).await, Some(SIZE));
        // Who waits can still leave
        c_session.close();
        assert!(matches!(c.read().await, Err(ReadError::Closed)));
        b.let_others_go_on();
        assert_eq!(LARGE_PACKETS.available_permits(), 1);

        // Nobody can keep it for ever
        let kept = LARGE_PACKETS.acquire().await.unwrap();
        let (_session, mut reader, mut server) = connected().await;
        let large = PacketCodec::new().encode(&RawPacket::new(1, vec![0; 2_000_000].into())).unwrap();
        let started = tokio::time::Instant::now();
        // Not every system has room for all of it before somebody reads
        let (written, packet) = tokio::join!(server.write_all(&large), reader.read());
        written.unwrap();
        assert_eq!(packet.unwrap().data.len(), 2_000_000);
        assert!(started.elapsed() >= LARGE_PACKET_TIMEOUT);
        drop(kept);
    }

    #[tokio::test]
    async fn takes_what_arrived_already_and_keeps_the_error_for_later() {
        let (_session, mut reader, mut server) = connected().await;
        let mut codec = PacketCodec::new();
        let mut bytes = Vec::new();
        for id in 1..=3 {
            bytes.extend_from_slice(&codec.encode(&packet(id, b"data")).unwrap());
        }
        // A length that never ends, and what comes before it
        let last = codec.encode(&packet(4, b"last")).unwrap();
        server.write_all(&bytes).await.unwrap();
        assert_eq!(reader.read().await.unwrap().id, 1);
        assert_eq!(reader.read_waiting().map(|packet| packet.id), Some(2));
        assert_eq!(reader.read_waiting().map(|packet| packet.id), Some(3));
        assert!(reader.read_waiting().is_none());

        server.write_all(&last[..3]).await.unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(reader.read_waiting().is_none(), "a part of it is missing");
        // Compressed packets have to say how large they are, this one lies
        server.write_all(&last[3..]).await.unwrap();
        assert_eq!(reader.read().await.unwrap().data, &b"last"[..]);
        reader.codec.enable_compression(0);
        server.write_all(&[2, 0, 5, 3, 5, 1, 1, 2, 0, 6]).await.unwrap();
        assert_eq!(reader.read().await.unwrap().id, 5);
        assert!(reader.read_waiting().is_none());
        assert!(matches!(reader.read().await, Err(ReadError::Failed(_))));
    }

    #[tokio::test]
    async fn a_server_with_only_large_packets_does_not_stop_the_others() {
        const PACKETS: usize = 30;
        let _alone = LARGE_PACKETS_IN_TESTS.lock().await;
        let compression = ConnectionSettings { encryption: None, compression: Some(256) };
        let mut players = Vec::new();
        for _ in 0..2 {
            let (session, mut reader, mut server) = connected().await;
            let mut codec = PacketCodec::new();
            codec.apply(&compression);
            reader.apply(&compression);
            let large = codec.encode(&RawPacket::new(1, vec![0; 2_000_000].into())).unwrap();
            server.write_all(&large.repeat(PACKETS)).await.unwrap();
            players.push((session, reader, server));
        }
        let [(_a, greedy, _), (_b, other, _)] = &mut players[..] else { unreachable!() };
        let mut done = 0;
        let all_of_greedy = async {
            for _ in 0..PACKETS {
                greedy.read().await.unwrap();
                done += 1;
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        };
        let some_of_other = async {
            for _ in 0..5 {
                other.read().await.unwrap();
            }
        };
        tokio::select! {
            () = all_of_greedy => panic!("the other one got nothing"),
            () = some_of_other => {}
        }
        // They take turns
        assert!(done < PACKETS / 2, "{done} came first");
    }

    #[tokio::test]
    async fn reads_what_arrived_together_with_the_last_unencrypted_packet() {
        let (session, mut reader, mut server) = connected().await;
        let (player_settings, server_settings) = encryption();
        let mut codec = PacketCodec::new();
        let mut sent = codec.encode(&packet(1, b"hello").with_settings_after(server_settings)).unwrap().to_vec();
        sent.extend(codec.encode(&packet(2, b"first")).unwrap());
        let last = codec.encode(&packet(3, b"second")).unwrap();
        sent.extend(&last[..3]);
        server.write_all(&sent).await.unwrap();

        assert_eq!(reader.read().await.unwrap().id, 1);
        reader.apply(&player_settings);
        assert_eq!(reader.read().await.unwrap().data, b"first"[..]);
        server.write_all(&last[3..]).await.unwrap();
        assert_eq!(reader.read().await.unwrap().data, b"second"[..]);

        drop(server);
        assert!(matches!(reader.read().await, Err(ReadError::EndOfStream)));
        assert!(!session.is_closed());
    }

    #[tokio::test]
    async fn there_is_no_buffer_while_nothing_comes() {
        let (_session, mut reader, mut server) = connected().await;
        let mut codec = PacketCodec::new();
        // The last read of a large packet fills the buffer to its end, that of a small one doesn't
        for size in [300_000, 10, 20, 30, 1_000_000, 40, 50, 1_000_000] {
            let sent = RawPacket::new(1, vec![7; size].into());
            let encoded = codec.encode(&sent).unwrap().repeat(2);
            // At the same time, as the system doesn't always have room for all of it
            let read = async { [reader.read().await.unwrap().data, reader.read().await.unwrap().data] };
            let (written, received) = tokio::join!(server.write_all(&encoded), read);
            written.unwrap();
            assert_eq!(received, [sent.data.clone(), sent.data]);
            // Reading on is what finds the buffer empty
            assert!(tokio::time::timeout(Duration::from_millis(50), reader.read()).await.is_err());
            assert_eq!(reader.buffer.capacity(), 0, "after {size} bytes");
        }
    }

    #[tokio::test]
    async fn a_server_that_reads_nothing_does_not_keep_the_connection() {
        let (session, reader, mut server) = connected().await;
        for _ in 0..64 {
            session.send_packet(&RawPacket::new(1, vec![7; 1024 * 1024].into())).unwrap();
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(session.queued() > 0, "the system has bigger buffers than expected");
        session.close();
        drop(reader);
        tokio::time::sleep(LAST_PACKETS + Duration::from_secs(1)).await;
        assert!(session.outgoing.is_closed());
        // The connection is gone too, after what the system had taken already
        let mut rest = vec![0; 1024 * 1024];
        while server.read(&mut rest).await.is_ok_and(|read| read > 0) {}
    }

    #[tokio::test]
    async fn who_makes_us_send_has_to_wait_for_a_server_that_does_not_read() {
        // Nobody writes what is in these queues
        let (session, _reader, mut take) = DownstreamSession::with_queue().await;
        let (other, _other_reader, _take) = DownstreamSession::with_queue().await;
        // Not before they are connected, as that would end by its timeout at once
        tokio::time::pause();
        let large = RawPacket::new(1, vec![7; MAX_QUEUED_BYTES / 2].into());
        session.send_packet(&large).unwrap();
        assert!(session.wait_for_server().await.is_ok());
        session.send_packet(&large).unwrap();
        assert!(session.is_behind());
        assert!(matches!(session.wait_for_server().await, Err(ReadError::TimedOut)));
        session.close();
        assert!(session.wait_for_server().await.is_ok());
        assert_eq!(take().len(), 2);

        // Many answers to packets that are almost nothing
        for _ in 0..=MAX_QUEUED {
            other.send_packet(&packet(1, b"")).unwrap();
        }
        assert!(other.is_behind());
    }

    #[tokio::test]
    async fn the_kernel_keeps_less_of_a_server_if_the_memory_is_limited() {
        const GIB: u64 = 1024 * 1024 * 1024;
        assert_eq!(receive_buffer(None), None);
        assert_eq!(receive_buffer(Some(2 * GIB)), None);
        let small = receive_buffer(Some(GIB / 16));
        assert_eq!(small, Some(128 * 1024));

        #[cfg(target_os = "linux")]
        for host in ["127.0.0.1:0", "[::1]:0"] {
            use std::os::fd::AsRawFd;

            let listener = TcpListener::bind(host).await.unwrap();
            let mut stream = open(listener.local_addr().unwrap(), small).await.unwrap();
            let (mut server, _) = listener.accept().await.unwrap();
            let sending = tokio::spawn(async move { while server.write_all(&[7; 64 * 1024]).await.is_ok() {} });
            // The kernel would take more and more while it is read fast
            let mut bytes = vec![0; 1024 * 1024];
            let mut read = 0;
            while read < 200 * 1024 * 1024 {
                read += stream.read(&mut bytes).await.unwrap();
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
            let mut unread: libc::c_int = 0;
            // SAFETY: the socket is open, and this only writes the number
            assert_eq!(unsafe { libc::ioctl(stream.as_raw_fd(), libc::FIONREAD, &mut unread) }, 0);
            assert!((1..=256 * 1024).contains(&unread), "{unread} bytes");
            sending.abort();
        }
    }

    #[tokio::test]
    async fn what_was_written_does_not_wait_anymore() {
        let (session, _reader, mut server) = connected().await;
        for _ in 0..4 {
            session.send_packet(&RawPacket::new(1, vec![7; MAX_QUEUED_BYTES / 2].into())).unwrap();
        }
        assert!(session.is_behind());
        let mut rest = vec![0; MAX_QUEUED_BYTES];
        let mut read = 0;
        while read < 2 * MAX_QUEUED_BYTES {
            read += server.read(&mut rest).await.unwrap();
        }
        session.wait_for_server().await.unwrap();
        while session.queued.bytes.load(Ordering::Relaxed) > 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    #[test]
    fn same_numeric_id_is_untagged_for_configuration_known_packs() {
        assert_eq!(ServerboundSelectKnownPacksPacket::PACKET_ID, ServerboundChatCommandPacket::PACKET_ID);
        let known_packs = RawPacket::new(ServerboundSelectKnownPacksPacket::PACKET_ID, Bytes::new());
        assert_eq!(known_packs.diagnostic_kind(), OutboundDiagnosticKind::None);
        assert_eq!(lifecycle_event_after_dequeue(known_packs.diagnostic_kind()), None);
    }

    #[test]
    fn tagged_command_has_dequeue_then_successful_write_events_only() {
        let command = RawPacket::new(ServerboundChatCommandPacket::PACKET_ID, Bytes::new())
            .with_java_chat_command_diagnostic();
        assert_eq!(
            lifecycle_event_after_dequeue(command.diagnostic_kind()),
            Some(DownstreamLifecycleEvent::JavaChatCommandQueued)
        );
        assert_eq!(
            lifecycle_event_after_write(command.diagnostic_kind(), true),
            Some(DownstreamLifecycleEvent::JavaChatCommandWritten)
        );
        assert_eq!(lifecycle_event_after_write(command.diagnostic_kind(), false), None);
    }

    #[test]
    fn a_packet_has_the_id_of_the_current_state() {
        let (outgoing, mut queue) = small_queue::unbounded();
        let (downstream, _connected) = DownstreamSession::new(outgoing);
        let packet = ServerboundKeepAlivePacket::new(7);
        for (state, id) in [(ProtocolState::Configuration, 4), (ProtocolState::Game, ServerboundKeepAlivePacket::PACKET_ID)] {
            downstream.set_state_sync(state);
            downstream.send(&packet).unwrap();
            assert!(matches!(queue.try_recv(), Ok(Outgoing::Packet(sent)) if sent.id == id));
        }
        downstream.set_state_sync(ProtocolState::Login);
        assert!(downstream.send(&packet).is_err());
        assert!(queue.try_recv().is_err());
    }
}
