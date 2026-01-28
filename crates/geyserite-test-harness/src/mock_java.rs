//! Mock Java server for testing
//!
//! Provides a mock TCP server that replays pre-recorded Java Edition protocol
//! packets in sequence. This enables deterministic, isolated E2E testing.
//!
//! ## Replay Strategy
//!
//! The mock server maintains two queues:
//! 1. **Expected requests (P→S)**: What we expect Geyserite to send
//! 2. **Queued responses (S→P)**: What we should send back
//!
//! When a packet is received from Geyserite, we:
//! 1. Record it for later comparison
//! 2. Send all queued S→P responses up to the next expected P→S packet

use crate::capture::{Capture, CaptureData, CaptureEntry};
use crate::error::{HarnessError, HarnessResult};
use geyserite_debug::{Direction, Protocol};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

/// Login state LoginCompression packet ID
const LOGIN_COMPRESSION_PACKET_ID: u32 = 3;

/// Configuration for the mock Java server
#[derive(Debug, Clone)]
pub struct MockJavaConfig {
    /// Port to listen on (0 for auto-assign)
    pub port: u16,
    /// Read timeout for packets
    pub read_timeout: Duration,
    /// Write timeout for packets
    pub write_timeout: Duration,
}

impl Default for MockJavaConfig {
    fn default() -> Self {
        Self {
            port: 0, // Auto-assign
            read_timeout: Duration::from_secs(10),
            write_timeout: Duration::from_secs(30), // Increased for large packets
        }
    }
}

/// Mock Java server that replays captured packet sequences
pub struct MockJavaServer {
    /// Configuration
    config: MockJavaConfig,
    /// TCP listener
    listener: TcpListener,
    /// Bound address
    bound_addr: SocketAddr,
    /// Sequence of S→P packets to send (ordered)
    response_queue: Arc<Mutex<VecDeque<QueuedPacket>>>,
    /// Expected P→S packets (for validation)
    expected_requests: Arc<Mutex<VecDeque<ExpectedPacket>>>,
    /// All received packets (for assertions)
    received_packets: Arc<Mutex<Vec<CaptureEntry>>>,
    /// Packet counter for timestamps
    packet_counter: Arc<AtomicUsize>,
    /// Whether the server is running
    running: Arc<AtomicBool>,
    /// Compression threshold (-1 = disabled, set after LoginCompression packet)
    compression_threshold: Arc<AtomicI32>,
}

/// A packet queued to be sent
#[derive(Debug, Clone)]
struct QueuedPacket {
    /// Raw packet data (already framed for TCP)
    data: Vec<u8>,
    /// Packet name for logging
    name: String,
    /// Original packet ID
    packet_id: u32,
    /// Whether this should be sent before waiting for a request
    /// (Some server packets are proactive, not responses)
    proactive: bool,
    /// Timestamp from capture (for sequencing)
    timestamp_us: u64,
}

/// An expected P→S packet
#[derive(Debug, Clone)]
struct ExpectedPacket {
    /// Packet ID
    packet_id: u32,
    /// Packet name
    name: String,
    /// Timestamp from capture
    timestamp_us: u64,
    /// Whether we've received this packet
    received: bool,
}

impl MockJavaServer {
    /// Create and start a new mock Java server
    pub async fn start(config: MockJavaConfig) -> HarnessResult<Self> {
        let addr = format!("127.0.0.1:{}", config.port);
        let listener = TcpListener::bind(&addr).await.map_err(|e| {
            HarnessError::MockServerError(format!("Failed to bind TCP listener: {}", e))
        })?;

        let bound_addr = listener.local_addr().map_err(|e| {
            HarnessError::MockServerError(format!("Failed to get local address: {}", e))
        })?;

        tracing::info!("Mock Java server listening on {}", bound_addr);

        Ok(Self {
            config,
            listener,
            bound_addr,
            response_queue: Arc::new(Mutex::new(VecDeque::new())),
            expected_requests: Arc::new(Mutex::new(VecDeque::new())),
            received_packets: Arc::new(Mutex::new(Vec::new())),
            packet_counter: Arc::new(AtomicUsize::new(0)),
            running: Arc::new(AtomicBool::new(true)),
            compression_threshold: Arc::new(AtomicI32::new(-1)),
        })
    }

    /// Get the address the server is bound to
    pub fn address(&self) -> SocketAddr {
        self.bound_addr
    }

    /// Get the port the server is bound to
    pub fn port(&self) -> u16 {
        self.bound_addr.port()
    }

    /// Load packet sequence from a capture file
    ///
    /// This extracts both:
    /// - S→P (server to proxy) packets as responses to queue
    /// - P→S (proxy to server) packets as expected requests
    pub fn load_from_capture(&mut self, capture: &Capture) {
        let mut response_queue = self.response_queue.lock();
        let mut expected_requests = self.expected_requests.lock();

        response_queue.clear();
        expected_requests.clear();

        // Get all Java packets sorted by timestamp
        let mut java_packets: Vec<_> = capture
            .entries
            .iter()
            .filter(|e| e.protocol == Protocol::Java)
            .collect();

        java_packets.sort_by_key(|e| e.timestamp_us);

        let mut s2p_count = 0;
        let mut p2s_count = 0;

        for entry in java_packets {
            match entry.direction {
                Direction::ServerToProxy => {
                    // This is a packet we need to send
                    // Prefer framed_base64 (wire-ready) > payload (needs framing) > legacy data
                    let data = if let Some(framed) = entry.get_framed_bytes() {
                        // Already framed - use directly
                        framed
                    } else if let Some(payload) = entry.data.as_raw_bytes() {
                        // Legacy format - need to add framing
                        frame_packet(payload)
                    } else {
                        continue;
                    };

                    response_queue.push_back(QueuedPacket {
                        data,
                        name: entry.packet_name.clone(),
                        packet_id: entry.packet_id,
                        proactive: false, // Will determine later
                        timestamp_us: entry.timestamp_us,
                    });
                    s2p_count += 1;
                }
                Direction::ProxyToServer => {
                    // This is a packet we expect to receive
                    expected_requests.push_back(ExpectedPacket {
                        packet_id: entry.packet_id,
                        name: entry.packet_name.clone(),
                        timestamp_us: entry.timestamp_us,
                        received: false,
                    });
                    p2s_count += 1;
                }
                _ => {}
            }
        }

        // Mark proactive packets - packets that come before the first expected request
        // or between expected requests with a big timestamp gap
        self.mark_proactive_packets(&mut response_queue, &expected_requests);

        eprintln!(
            "[MOCK JAVA] Loaded Java packet sequence: {} S→P responses, {} P→S expected requests",
            s2p_count,
            p2s_count
        );
    }

    /// Mark packets that should be sent proactively (server-initiated)
    fn mark_proactive_packets(
        &self,
        responses: &mut VecDeque<QueuedPacket>,
        requests: &VecDeque<ExpectedPacket>,
    ) {
        // Build a sorted list of request timestamps for efficient lookup
        let mut request_timestamps: Vec<u64> = requests.iter().map(|r| r.timestamp_us).collect();
        request_timestamps.sort();

        // For each response, check if it comes before the next expected request
        // This handles the complex sequencing where server sends many packets
        // before expecting client responses
        let mut req_idx = 0;

        for response in responses.iter_mut() {
            // Skip past any requests that came before this response
            while req_idx < request_timestamps.len()
                && request_timestamps[req_idx] < response.timestamp_us
            {
                req_idx += 1;
            }

            // If no more requests after this response, or response is before next request,
            // mark as proactive. Most server packets ARE proactive in Java protocol.
            // We'll send them in order regardless.
            response.proactive = true;
        }
    }

    /// Accept a connection from Geyserite
    pub async fn accept_connection(&self) -> HarnessResult<MockJavaSession> {
        let (stream, addr) = self.listener.accept().await.map_err(|e| {
            HarnessError::MockServerError(format!("Failed to accept connection: {}", e))
        })?;

        tracing::info!("Mock Java server accepted connection from {}", addr);

        let local_addr = stream.local_addr().ok();
        let peer_addr = stream.peer_addr().ok();
        eprintln!("[MOCK JAVA] Accepted connection: local={:?}, peer={:?}", local_addr, peer_addr);

        let session = MockJavaSession::new(
            stream,
            addr,
            self.response_queue.clone(),
            self.expected_requests.clone(),
            self.received_packets.clone(),
            self.packet_counter.clone(),
            self.running.clone(),
            self.config.read_timeout,
            self.config.write_timeout,
            self.compression_threshold.clone(),
        );

        Ok(session)
    }

    /// Accept a connection with timeout
    pub async fn accept_connection_timeout(
        &self,
        timeout_duration: Duration,
    ) -> HarnessResult<MockJavaSession> {
        timeout(timeout_duration, self.accept_connection())
            .await
            .map_err(|_| HarnessError::Timeout {
                operation: "accept_connection".to_string(),
            })?
    }

    /// Get all received packets
    pub fn received_packets(&self) -> Vec<CaptureEntry> {
        self.received_packets.lock().clone()
    }

    /// Get count of responses still in queue
    pub fn pending_response_count(&self) -> usize {
        self.response_queue.lock().len()
    }

    /// Get count of expected requests not yet received
    pub fn pending_request_count(&self) -> usize {
        self.expected_requests
            .lock()
            .iter()
            .filter(|r| !r.received)
            .count()
    }

    /// Stop the server
    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

/// A single Java client session (connection from Geyserite)
#[derive(Clone)]
pub struct MockJavaSession {
    /// Remote address
    pub remote_addr: SocketAddr,
    /// Shared stream wrapped for async operations
    stream: Arc<tokio::sync::Mutex<TcpStream>>,
    /// Response queue (shared with server)
    response_queue: Arc<Mutex<VecDeque<QueuedPacket>>>,
    /// Expected requests (shared with server)
    expected_requests: Arc<Mutex<VecDeque<ExpectedPacket>>>,
    /// Received packets
    received_packets: Arc<Mutex<Vec<CaptureEntry>>>,
    /// Packet counter
    packet_counter: Arc<AtomicUsize>,
    /// Running flag
    running: Arc<AtomicBool>,
    /// Read timeout
    read_timeout: Duration,
    /// Write timeout
    write_timeout: Duration,
    /// Compression threshold (-1 = disabled)
    compression_threshold: Arc<AtomicI32>,
    /// Counter for packets read from client (first 2 are always uncompressed)
    read_packet_count: Arc<AtomicUsize>,
}

impl MockJavaSession {
    #[allow(clippy::too_many_arguments)]
    fn new(
        stream: TcpStream,
        remote_addr: SocketAddr,
        response_queue: Arc<Mutex<VecDeque<QueuedPacket>>>,
        expected_requests: Arc<Mutex<VecDeque<ExpectedPacket>>>,
        received_packets: Arc<Mutex<Vec<CaptureEntry>>>,
        packet_counter: Arc<AtomicUsize>,
        running: Arc<AtomicBool>,
        read_timeout: Duration,
        write_timeout: Duration,
        compression_threshold: Arc<AtomicI32>,
    ) -> Self {
        Self {
            remote_addr,
            stream: Arc::new(tokio::sync::Mutex::new(stream)),
            response_queue,
            expected_requests,
            received_packets,
            packet_counter,
            running,
            read_timeout,
            write_timeout,
            compression_threshold,
            read_packet_count: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Send all proactive packets (server-initiated)
    pub async fn send_proactive_packets(&self) -> HarnessResult<usize> {
        let mut sent = 0;

        loop {
            // Check if next packet is proactive
            let packet = {
                let mut queue = self.response_queue.lock();
                if let Some(front) = queue.front() {
                    if front.proactive {
                        queue.pop_front()
                    } else {
                        None
                    }
                } else {
                    None
                }
            };

            if let Some(packet) = packet {
                // Check if compression is enabled
                let threshold = self.compression_threshold.load(Ordering::Relaxed);

                // Transform packet data for compression if needed
                let data_to_send = if threshold >= 0 {
                    reframe_for_compression(&packet.data)?
                } else {
                    packet.data.clone()
                };

                self.send_raw(&data_to_send).await?;
                tracing::debug!("Sent proactive packet: {} (id={}) compression={}",
                    packet.name, packet.packet_id, threshold >= 0);

                // If this was LoginCompression packet, enable compression for subsequent packets
                if packet.packet_id == LOGIN_COMPRESSION_PACKET_ID {
                    if let Some(extracted_threshold) = extract_compression_threshold(&packet.data) {
                        tracing::info!(
                            "Enabling compression with threshold {} for mock Java server (proactive)",
                            extracted_threshold
                        );
                        self.compression_threshold.store(extracted_threshold, Ordering::Relaxed);
                    }
                }

                sent += 1;
            } else {
                break;
            }
        }

        Ok(sent)
    }

    /// Send the next N responses from the queue
    pub async fn send_next_responses(&self, count: usize) -> HarnessResult<usize> {
        let mut sent = 0;

        for _ in 0..count {
            let packet = self.response_queue.lock().pop_front();

            if let Some(packet) = packet {
                // Check if compression is enabled
                let threshold = self.compression_threshold.load(Ordering::Relaxed);

                // Transform packet data for compression if needed
                let data_to_send = if threshold >= 0 {
                    // Compression is enabled - wrap in compression format
                    // The framed data is [length][packet_id][payload]
                    // We need to convert to [packet_length][data_length][packet_id][payload]
                    // For simplicity, we use data_length = 0 (uncompressed) for all packets
                    match reframe_for_compression(&packet.data) {
                        Ok(data) => data,
                        Err(e) => {
                            eprintln!("[MOCK JAVA] Failed to reframe packet {} (id={}): {:?}",
                                packet.name, packet.packet_id, e);
                            return Err(e);
                        }
                    }
                } else {
                    // No compression - send as-is
                    packet.data.clone()
                };

                eprintln!("[MOCK JAVA] Sending packet {} (id={}) size={} compression={}",
                    packet.name, packet.packet_id, data_to_send.len(), threshold >= 0);

                if let Err(e) = self.send_raw(&data_to_send).await {
                    eprintln!("[MOCK JAVA] Failed to send packet {} (id={}): {:?}",
                        packet.name, packet.packet_id, e);
                    return Err(e);
                }

                tracing::debug!(
                    "Sent response packet: {} (id={}) compression={}",
                    packet.name,
                    packet.packet_id,
                    threshold >= 0
                );

                // If this was LoginCompression packet, enable compression for subsequent packets
                if packet.packet_id == LOGIN_COMPRESSION_PACKET_ID {
                    // Extract threshold from packet data
                    // The framed format is [length][packet_id][threshold_varint]
                    if let Some(extracted_threshold) = extract_compression_threshold(&packet.data) {
                        tracing::info!(
                            "Enabling compression with threshold {} for mock Java server",
                            extracted_threshold
                        );
                        self.compression_threshold.store(extracted_threshold, Ordering::Relaxed);
                    }
                }

                sent += 1;
            } else {
                break;
            }
        }

        Ok(sent)
    }

    /// Read a packet from Geyserite
    ///
    /// Handles both compressed and uncompressed packet formats:
    /// - Uncompressed: [packet_length][packet_id][payload]
    /// - Compressed format: [packet_length][data_length][packet_id][payload]
    ///   where data_length=0 means uncompressed, >0 means compressed data follows
    ///
    /// The first 2 packets from Geyserite (Handshake, Login) are always uncompressed.
    /// After that, we use compression format if threshold is set.
    pub async fn read_packet(&self) -> HarnessResult<CaptureEntry> {
        let mut stream = self.stream.lock().await;
        let packet_num = self.read_packet_count.fetch_add(1, Ordering::Relaxed);
        let threshold = self.compression_threshold.load(Ordering::Relaxed);

        // First 2 packets (Handshake, Login) are always uncompressed format
        // After that, use compression format if threshold is positive
        let use_compression_format = threshold >= 0 && packet_num >= 2;

        // Read packet length (varint)
        let packet_len = self.read_varint(&mut *stream).await?;
        if packet_len == 0 {
            return Err(HarnessError::ConnectionFailed("Empty packet".to_string()));
        }

        // Read packet data
        let mut raw_data = vec![0u8; packet_len as usize];
        timeout(self.read_timeout, stream.read_exact(&mut raw_data))
            .await
            .map_err(|_| HarnessError::Timeout {
                operation: "read_packet_data".to_string(),
            })?
            .map_err(HarnessError::Io)?;

        // Handle compression format if enabled
        let (packet_id, final_data) = if use_compression_format {
            // Compression format: [data_length][data]
            // where data_length=0 means uncompressed, >0 means compressed
            let (data_length, consumed) = read_varint(&raw_data);
            let inner_data = &raw_data[consumed..];

            if data_length == 0 {
                // Uncompressed - data is [packet_id][payload]
                let (id, id_consumed) = read_varint(inner_data);
                eprintln!("[MOCK JAVA READ] Compression format, uncompressed: data_length=0, packet_id={}", id);
                (id, inner_data.to_vec())
            } else {
                // Compressed - need to decompress
                use std::io::Read;
                let mut decoder = flate2::read::ZlibDecoder::new(inner_data);
                let mut decompressed = Vec::with_capacity(data_length as usize);
                decoder.read_to_end(&mut decompressed)
                    .map_err(|e| HarnessError::MockServerError(format!("Failed to decompress: {}", e)))?;

                let (id, _) = read_varint(&decompressed);
                eprintln!("[MOCK JAVA READ] Compression format, compressed: data_length={}, packet_id={}", data_length, id);
                (id, decompressed)
            }
        } else {
            // No compression - data is [packet_id][payload]
            let (id, _) = read_varint(&raw_data);
            eprintln!("[MOCK JAVA READ] No compression: packet_id={}", id);
            (id, raw_data)
        };

        // Create capture entry
        let timestamp = self.packet_counter.fetch_add(1000, Ordering::Relaxed) as u64;

        let entry = CaptureEntry {
            timestamp_us: timestamp,
            direction: Direction::ProxyToServer,
            protocol: Protocol::Java,
            packet_id,
            packet_name: format!("Java_0x{:02X}", packet_id),
            session_state: "Unknown".to_string(),
            size_bytes: final_data.len(),
            data: CaptureData::Raw(final_data),
            framed_base64: None,
            payload_base64: None,
        };

        self.received_packets.lock().push(entry.clone());

        // Mark expected request as received
        {
            let mut requests = self.expected_requests.lock();
            if let Some(expected) = requests.iter_mut().find(|r| !r.received && r.packet_id == packet_id) {
                expected.received = true;
            }
        }

        Ok(entry)
    }

    /// Read a varint from the stream
    async fn read_varint(&self, stream: &mut TcpStream) -> HarnessResult<i32> {
        let mut value = 0i32;
        let mut shift = 0;

        loop {
            let mut byte = [0u8; 1];
            timeout(self.read_timeout, stream.read_exact(&mut byte))
                .await
                .map_err(|_| HarnessError::Timeout {
                    operation: "read_varint".to_string(),
                })?
                .map_err(HarnessError::Io)?;

            value |= ((byte[0] & 0x7F) as i32) << shift;
            if byte[0] & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift >= 35 {
                return Err(HarnessError::MockServerError("Varint too large".to_string()));
            }
        }

        Ok(value)
    }

    /// Send raw packet data (already framed)
    pub async fn send_raw(&self, data: &[u8]) -> HarnessResult<()> {
        use tokio::io::AsyncWriteExt;

        let mut stream = self.stream.lock().await;

        // Track how many bytes we actually write
        let bytes_to_write = data.len();
        static TOTAL_BYTES_WRITTEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

        let start = std::time::Instant::now();
        let write_result = timeout(self.write_timeout, stream.write_all(data))
            .await
            .map_err(|_| HarnessError::Timeout {
                operation: "send_packet".to_string(),
            })?
            .map_err(|e| HarnessError::MockServerError(format!("Failed to write: {}", e)));
        let write_time = start.elapsed();

        if write_time > std::time::Duration::from_millis(100) {
            eprintln!("[MOCK JAVA SEND] SLOW write: {} bytes took {:?}", bytes_to_write, write_time);
        }

        if let Err(ref e) = write_result {
            eprintln!("[MOCK JAVA SEND] Write failed for {} bytes: {:?}", bytes_to_write, e);
        }
        write_result?;

        let total = TOTAL_BYTES_WRITTEN.fetch_add(bytes_to_write, std::sync::atomic::Ordering::Relaxed) + bytes_to_write;
        if total % 50000 < bytes_to_write || total < 1000 {
            eprintln!("[MOCK JAVA SEND] Written {} bytes (total: {} bytes)", bytes_to_write, total);
        }

        let flush_result = timeout(self.write_timeout, stream.flush())
            .await
            .map_err(|_| HarnessError::Timeout {
                operation: "flush".to_string(),
            })?
            .map_err(|e| HarnessError::MockServerError(format!("Failed to flush: {}", e)));

        if let Err(ref e) = flush_result {
            eprintln!("[MOCK JAVA SEND] Flush failed: {:?}", e);
        }
        flush_result?;

        Ok(())
    }

    /// Handle packets in a loop: send responses continuously, receive requests
    ///
    /// The Java protocol is mostly server-driven - the server sends many packets
    /// in sequence without waiting for client responses. This function:
    /// 1. Sends packets from the queue continuously (with small delays)
    /// 2. Reads any incoming packets (non-blocking)
    /// 3. Records received packets for later comparison
    pub async fn handle_packets(&self) -> HarnessResult<()> {
        let total_queued = self.response_queue.lock().len();
        let compression_threshold = self.compression_threshold.load(Ordering::Relaxed);
        eprintln!(
            "[MOCK JAVA] Starting Java packet handler with {} queued responses, compression={}",
            total_queued, compression_threshold
        );

        let mut total_sent = 0;
        let mut iteration = 0;

        // Send packets in batches, reading incoming packets between batches
        while self.running.load(Ordering::Relaxed) {
            iteration += 1;
            if iteration > 55 {
                eprintln!("[MOCK JAVA] Starting iteration {} (running={})", iteration, self.running.load(Ordering::Relaxed));
            }

            // Send a batch of packets (up to 10 at a time)
            let remaining_before = self.response_queue.lock().len();
            let sent = match self.send_next_responses(10).await {
                Ok(sent) => sent,
                Err(e) => {
                    eprintln!("[MOCK JAVA] Error sending responses at iteration {}: {:?}", iteration, e);
                    return Err(e);
                }
            };

            if sent > 0 {
                total_sent += sent;
                // Log every 50 packets to avoid spam
                if total_sent % 50 == 0 || total_sent <= 20 {
                    eprintln!("[MOCK JAVA] Sent {} packets (total: {}/{}, remaining: {})",
                        sent, total_sent, total_queued, remaining_before - sent);
                }
                // Small delay between batches to allow processing
                tokio::time::sleep(Duration::from_millis(10)).await;
            } else {
                // No packets sent - check why
                let remaining = self.response_queue.lock().len();
                if remaining > 0 && iteration % 10 == 0 {
                    eprintln!("[MOCK JAVA] No packets sent at iteration {}, {} remaining in queue", iteration, remaining);
                }
            }

            // Try to read any incoming packets (non-blocking)
            if iteration % 10 == 0 {
                eprintln!("[MOCK JAVA] Iteration {} - trying to read from Geyserite (running={})", iteration, self.running.load(Ordering::Relaxed));
            }
            match timeout(Duration::from_millis(50), self.read_packet()).await {
                Ok(Ok(entry)) => {
                    eprintln!(
                        "[MOCK JAVA] Received packet from Geyserite: {} (id={})",
                        entry.packet_name,
                        entry.packet_id
                    );
                }
                Ok(Err(HarnessError::ConnectionFailed(msg))) => {
                    eprintln!("[MOCK JAVA] Java connection closed: {}", msg);
                    break;
                }
                Ok(Err(e)) => {
                    eprintln!("[MOCK JAVA] Error reading Java packet: {}", e);
                }
                Err(_) => {
                    // Timeout is expected - we're just checking for packets
                }
            }

            // If we've sent all packets and there's nothing left, we're done
            if sent == 0 && self.response_queue.lock().is_empty() {
                eprintln!("[MOCK JAVA] All packets sent, waiting for final packets from client...");
                // Wait a bit for any final packets from client
                tokio::time::sleep(Duration::from_millis(500)).await;

                // Check for more incoming
                while let Ok(Ok(entry)) =
                    timeout(Duration::from_millis(100), self.read_packet()).await
                {
                    eprintln!(
                        "[MOCK JAVA] Received late Java packet: {} (id={})",
                        entry.packet_name,
                        entry.packet_id
                    );
                }
                break;
            }
        }

        eprintln!(
            "[MOCK JAVA] Handler finished. Total sent: {}/{}, received: {}",
            total_sent,
            total_queued,
            self.received_count()
        );
        Ok(())
    }

    /// Send responses until we hit the next expected request timestamp
    async fn send_responses_until_next_request(&self) -> HarnessResult<usize> {
        let mut sent = 0;

        loop {
            // Get next expected request timestamp
            let next_request_ts = {
                let requests = self.expected_requests.lock();
                requests
                    .iter()
                    .find(|r| !r.received)
                    .map(|r| r.timestamp_us)
            };

            // Get next response
            let response = {
                let mut queue = self.response_queue.lock();
                if let Some(front) = queue.front() {
                    // Send if no pending request or response comes before next request
                    let should_send = next_request_ts
                        .map(|ts| front.timestamp_us < ts)
                        .unwrap_or(true);

                    if should_send {
                        queue.pop_front()
                    } else {
                        None
                    }
                } else {
                    None
                }
            };

            if let Some(packet) = response {
                self.send_raw(&packet.data).await?;
                tracing::debug!("Sent response: {} (id={})", packet.name, packet.packet_id);
                sent += 1;
            } else {
                break;
            }
        }

        Ok(sent)
    }

    /// Get count of packets received
    pub fn received_count(&self) -> usize {
        self.received_packets.lock().len()
    }

    /// Get count of responses still pending
    pub fn pending_responses(&self) -> usize {
        self.response_queue.lock().len()
    }
}

/// Frame a packet for TCP transmission
///
/// Input: raw packet bytes (packet_id varint + data)
/// Output: [length varint][packet bytes]
fn frame_packet(data: &[u8]) -> Vec<u8> {
    let mut framed = write_varint(data.len() as i32);
    framed.extend_from_slice(data);
    framed
}

/// Read a varint from bytes
fn read_varint(data: &[u8]) -> (u32, usize) {
    let mut value = 0u32;
    let mut shift = 0;
    let mut consumed = 0;

    for &byte in data {
        consumed += 1;
        value |= ((byte & 0x7F) as u32) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 35 {
            break;
        }
    }

    (value, consumed)
}

/// Write a varint to bytes
fn write_varint(value: i32) -> Vec<u8> {
    let mut result = Vec::new();
    let mut v = value as u32;
    loop {
        let mut byte = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        result.push(byte);
        if v == 0 {
            break;
        }
    }
    result
}

/// Reframe a packet for compression format
///
/// Input: [length][packet_id][payload] (old uncompressed format)
/// Output: [packet_length][data_length=0][packet_id][payload] (compression format, uncompressed)
///
/// The data_length = 0 indicates the packet is NOT compressed (below threshold).
fn reframe_for_compression(framed_data: &[u8]) -> HarnessResult<Vec<u8>> {
    // Parse the old framed format to extract packet_id and payload
    let (length, length_consumed) = read_varint(framed_data);
    if length_consumed == 0 || framed_data.len() < length_consumed + length as usize {
        return Err(HarnessError::MockServerError("Invalid framed packet".to_string()));
    }

    // The inner data is [packet_id][payload]
    let inner_data = &framed_data[length_consumed..length_consumed + length as usize];

    // New format: [packet_length][data_length=0][inner_data]
    // packet_length = varint_size(0) + inner_data.len() = 1 + inner_data.len()
    let data_length_bytes = write_varint(0); // data_length = 0 means uncompressed
    let packet_length = data_length_bytes.len() + inner_data.len();

    let mut result = Vec::with_capacity(5 + packet_length);
    result.extend_from_slice(&write_varint(packet_length as i32));
    result.extend_from_slice(&data_length_bytes);
    result.extend_from_slice(inner_data);

    Ok(result)
}

/// Extract compression threshold from a LoginCompression packet
///
/// Framed format: [length][packet_id=3][threshold_varint]
fn extract_compression_threshold(framed_data: &[u8]) -> Option<i32> {
    // Parse length
    let (length, length_consumed) = read_varint(framed_data);
    if length_consumed == 0 || framed_data.len() < length_consumed + length as usize {
        return None;
    }

    // Parse packet ID
    let inner_data = &framed_data[length_consumed..];
    let (packet_id, id_consumed) = read_varint(inner_data);
    if id_consumed == 0 || packet_id != LOGIN_COMPRESSION_PACKET_ID as u32 {
        return None;
    }

    // Parse threshold
    let threshold_data = &inner_data[id_consumed..];
    let (threshold, _) = read_varint(threshold_data);
    Some(threshold as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_varint_roundtrip() {
        for value in [0, 1, 127, 128, 255, 256, 16383, 16384, 2097151] {
            let encoded = write_varint(value);
            let (decoded, _) = read_varint(&encoded);
            assert_eq!(value as u32, decoded);
        }
    }

    #[test]
    fn test_frame_packet() {
        // Packet with ID 0 and no data
        let packet = vec![0x00];
        let framed = frame_packet(&packet);
        assert_eq!(framed, vec![0x01, 0x00]); // length=1, packet_id=0

        // Packet with ID 1 and some data
        let packet = vec![0x01, 0xAB, 0xCD];
        let framed = frame_packet(&packet);
        assert_eq!(framed, vec![0x03, 0x01, 0xAB, 0xCD]); // length=3
    }

    #[tokio::test]
    async fn test_server_start() {
        let config = MockJavaConfig {
            port: 0, // Auto-assign
            ..Default::default()
        };
        let server = MockJavaServer::start(config).await.unwrap();
        assert!(server.port() > 0);
    }
}
