//! Test harness for replaying packet captures
//!
//! Orchestrates mock Bedrock client, mock Java server, and Geyserite
//! to replay and verify packet sequences.

use crate::capture::{Capture, CaptureEntry};
use crate::comparator::{CompareConfig, CompareResult, Comparator};
use crate::error::{HarnessError, HarnessResult};
use crate::mock_bedrock::{MockBedrockClient, MockBedrockConfig};
use crate::mock_java::{MockJavaConfig, MockJavaServer};
// Direction is re-exported from crate root
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tokio::time::{sleep, timeout};

/// Test harness configuration
#[derive(Debug, Clone)]
pub struct TestHarnessConfig {
    /// Path to Geyserite binary
    pub geyserite_binary: String,
    /// Path to Geyserite config file
    pub geyserite_config: String,
    /// Bedrock listen port for Geyserite
    pub bedrock_port: u16,
    /// Java server port (mock server will listen here)
    pub java_port: u16,
    /// Timeout for operations
    pub timeout: Duration,
    /// Whether to capture packets during replay
    pub capture_replay: bool,
    /// Comparison configuration
    pub compare_config: CompareConfig,
}

impl Default for TestHarnessConfig {
    fn default() -> Self {
        Self {
            geyserite_binary: "cargo".to_string(),
            geyserite_config: "config-test.yml".to_string(),
            bedrock_port: 19132,
            java_port: 25565,
            timeout: Duration::from_secs(30),
            capture_replay: false,
            compare_config: CompareConfig::default(),
        }
    }
}

/// Test harness for E2E testing with packet replay
pub struct TestHarness {
    /// Configuration
    config: TestHarnessConfig,
    /// Reference capture (from Java Geyser)
    reference: Capture,
    /// Mock Bedrock client
    mock_bedrock: Option<MockBedrockClient>,
    /// Mock Java server
    mock_java: Option<MockJavaServer>,
    /// Geyserite process
    geyserite_process: Option<Child>,
    /// Packets received during replay (P→C direction)
    bedrock_received: Vec<CaptureEntry>,
    /// Packets sent to Java during replay (P→S direction)
    java_received: Vec<CaptureEntry>,
}

impl TestHarness {
    /// Create a test harness from a capture file
    pub async fn from_capture_file<P: AsRef<Path>>(
        path: P,
        config: TestHarnessConfig,
    ) -> HarnessResult<Self> {
        let capture = Capture::load(path).await?;
        Ok(Self::from_capture(capture, config))
    }

    /// Create a test harness from a capture
    pub fn from_capture(capture: Capture, config: TestHarnessConfig) -> Self {
        Self {
            config,
            reference: capture,
            mock_bedrock: None,
            mock_java: None,
            geyserite_process: None,
            bedrock_received: Vec::new(),
            java_received: Vec::new(),
        }
    }

    /// Initialize the test harness (start mock server, don't start Geyserite yet)
    pub async fn initialize(&mut self) -> HarnessResult<()> {
        // Start mock Java server
        let java_config = MockJavaConfig {
            port: self.config.java_port,
            ..Default::default()
        };
        let mut mock_java = MockJavaServer::start(java_config).await?;

        // Load packet sequence from capture (S→P responses and P→S expected requests)
        mock_java.load_from_capture(&self.reference);

        self.mock_java = Some(mock_java);

        tracing::info!("Test harness initialized");
        Ok(())
    }

    /// Start Geyserite process
    pub async fn start_geyserite(&mut self) -> HarnessResult<()> {
        let java_port = self
            .mock_java
            .as_ref()
            .map(|s| s.port())
            .ok_or_else(|| HarnessError::ConfigError("Mock Java server not initialized".to_string()))?;

        // The config with the ports of this run
        let config_dir = std::env::temp_dir().join("geyserite-test");
        std::fs::create_dir_all(&config_dir)
            .map_err(|e| HarnessError::ConfigError(format!("Failed to create config dir: {}", e)))?;

        let config_path = config_dir.join("config-test.yml");
        let config_content = format!(r#"bedrock:
  address: 0.0.0.0:{}
  transport: both
  webrtc-port: {}
  motd1: "Test Geyserite"
  motd2: "E2E Testing"
  server_name: "Geyserite Test"

remote:
  address: 127.0.0.1
  port: {}
  auth-type: offline

advanced:
  bedrock:
    validate-bedrock-login: false
"#, self.config.bedrock_port, self.config.bedrock_port + 100, java_port);

        std::fs::write(&config_path, config_content)
            .map_err(|e| HarnessError::ConfigError(format!("Failed to write config: {}", e)))?;

        tracing::info!("Created test config at {} (bedrock={}, java={})",
            config_path.display(), self.config.bedrock_port, java_port);

        // Build Geyserite with test configuration (use debug for faster compile)
        let process = Command::new(&self.config.geyserite_binary)
            .args(["run", "--manifest-path", concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml")])
            .args(["-p", "geyserite-standalone", "--", "--config"])
            .arg(&config_path)
            // Where it keeps its data
            .current_dir(&config_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| HarnessError::MockServerError(format!("Failed to start Geyserite: {}", e)))?;

        self.geyserite_process = Some(process);

        // Wait for Geyserite to compile and start listening
        // Poll for server readiness instead of fixed sleep
        tracing::info!("Waiting for Geyserite to compile and start...");

        let addr: SocketAddr = format!("127.0.0.1:{}", self.config.bedrock_port)
            .parse()
            .unwrap();

        // Try pinging for up to 90 seconds (cargo compile can be slow)
        let start = std::time::Instant::now();
        let max_wait = Duration::from_secs(90);
        let mut ready = false;

        while start.elapsed() < max_wait {
            // Try a UDP socket to see if port is reachable
            match tokio::net::UdpSocket::bind("0.0.0.0:0").await {
                Ok(sock) => {
                    // Send a RakNet ping packet (UnconnectedPing = 0x01)
                    // Format: [0x01, time (8 bytes), magic (16 bytes), client_guid (8 bytes)]
                    let mut ping = Vec::with_capacity(33);
                    ping.push(0x01); // UnconnectedPing
                    ping.extend_from_slice(&0i64.to_be_bytes()); // time
                    ping.extend_from_slice(&[0x00, 0xff, 0xff, 0x00, 0xfe, 0xfe, 0xfe, 0xfe, 0xfd, 0xfd, 0xfd, 0xfd, 0x12, 0x34, 0x56, 0x78]); // magic
                    ping.extend_from_slice(&12345u64.to_be_bytes()); // client_guid

                    if sock.send_to(&ping, addr).await.is_ok() {
                        // Wait briefly for response
                        let mut buf = [0u8; 1024];
                        match tokio::time::timeout(
                            Duration::from_millis(500),
                            sock.recv_from(&mut buf)
                        ).await {
                            Ok(Ok((len, _))) if len > 0 && buf[0] == 0x1c => {
                                // Got UnconnectedPong (0x1c) - server is ready!
                                ready = true;
                                tracing::info!("Geyserite is ready (responded to ping after {:?})", start.elapsed());
                                break;
                            }
                            _ => {
                                // No response yet, keep waiting
                            }
                        }
                    }
                }
                Err(_) => {}
            }

            sleep(Duration::from_millis(500)).await;
        }

        if !ready {
            return Err(HarnessError::Timeout {
                operation: format!("Geyserite startup (waited {:?})", max_wait),
            });
        }

        tracing::info!("Geyserite started on port {}", self.config.bedrock_port);
        Ok(())
    }

    /// Connect mock Bedrock client to Geyserite
    pub async fn connect_bedrock(&mut self) -> HarnessResult<()> {
        let addr: SocketAddr = format!("127.0.0.1:{}", self.config.bedrock_port)
            .parse()
            .map_err(|e| HarnessError::ConfigError(format!("Invalid address: {}", e)))?;

        let bedrock_config = MockBedrockConfig::default();
        let mut client = MockBedrockClient::new(addr, bedrock_config);
        client.connect().await?;

        self.mock_bedrock = Some(client);

        tracing::info!("Mock Bedrock client connected");
        Ok(())
    }

    /// Replay the capture and collect results
    ///
    /// This sends all C→P packets from the capture to Geyserite
    /// and collects P→C responses for comparison.
    pub async fn replay(&mut self) -> HarnessResult<ReplayResult> {
        let mock_bedrock = self
            .mock_bedrock
            .as_mut()
            .ok_or_else(|| HarnessError::ConfigError("Mock Bedrock client not connected".to_string()))?;

        let mock_java = self
            .mock_java
            .as_ref()
            .ok_or_else(|| HarnessError::ConfigError("Mock Java server not initialized".to_string()))?;

        // Get packets to replay (C→P direction)
        let client_packets = self.reference.client_to_proxy();
        let expected_responses = self.reference.proxy_to_client();

        tracing::info!(
            "Replaying {} client packets, expecting {} responses",
            client_packets.len(),
            expected_responses.len()
        );

        let mut sent_count = 0;
        let mut received_count = 0;
        let mut errors = Vec::new();
        let mut java_session = None;
        let mut java_handle = None;

        let mut compression_enabled = false;

        // Send each client packet
        for (i, entry) in client_packets.iter().enumerate() {
            let is_request_network_settings = entry.packet_name.contains("RequestNetworkSettings")
                || entry.packet_id == 193;

            // Check if packet data is corrupted (toString() instead of binary)
            // These packets have their class name as the first bytes: "Client..."
            let has_corrupt_data = if let Some(data) = entry.data.as_raw_bytes() {
                // Check if data starts with "Client" (ASCII: 67, 108, 105, 101, 110, 116)
                data.len() >= 6 && data[0..6] == [67, 108, 105, 101, 110, 116]
            } else {
                false
            };

            if has_corrupt_data {
                tracing::warn!(
                    "Skipping packet {} (ID {}) - has toString() data instead of binary",
                    entry.packet_name, entry.packet_id
                );
                continue;
            }

            if entry.data.has_raw_bytes() {
                match mock_bedrock.send_capture_entry(entry).await {
                    Ok(()) => {
                        sent_count += 1;
                        tracing::debug!("Sent packet {}: {}", i, entry.packet_name);
                    }
                    Err(e) => {
                        errors.push(format!("Failed to send packet {}: {}", entry.packet_name, e));
                    }
                }

                // After sending RequestNetworkSettings, wait for NetworkSettings response
                // and enable compression
                if is_request_network_settings && !compression_enabled {
                    tracing::info!("Sent RequestNetworkSettings, waiting for NetworkSettings response...");

                    // Wait for NetworkSettings response (with timeout)
                    match timeout(Duration::from_secs(5), mock_bedrock.receive_packet()).await {
                        Ok(Ok(response)) => {
                            received_count += 1;
                            tracing::info!(
                                "Received {} (ID {}), enabling compression",
                                response.packet_name,
                                response.packet_id
                            );
                            self.bedrock_received.push(response);

                            // Enable compression for subsequent packets
                            mock_bedrock.enable_compression();
                            compression_enabled = true;
                        }
                        Ok(Err(e)) => {
                            tracing::warn!("Failed to receive NetworkSettings: {:?}", e);
                            errors.push(format!("Failed to receive NetworkSettings: {:?}", e));
                        }
                        Err(_) => {
                            tracing::warn!("Timeout waiting for NetworkSettings");
                            errors.push("Timeout waiting for NetworkSettings".to_string());
                        }
                    }
                }

                // After sending Login packet, wait longer for server to process
                // Login is a large packet (~588KB) that gets fragmented
                let is_login = entry.packet_name.contains("LoginPacket") || entry.packet_id == 1;
                if is_login {
                    tracing::info!("Sent Login packet, waiting for server to process...");
                    // Wait for Login to be fully delivered and acknowledged
                    sleep(Duration::from_millis(500)).await;

                    // Collect all pending responses (PlayStatus, ResourcePacksInfo, etc.)
                    eprintln!("[HARNESS] Collecting responses after Login...");
                    let mut login_responses = 0;
                    loop {
                        match timeout(Duration::from_millis(200), mock_bedrock.receive_packet()).await {
                            Ok(Ok(response)) => {
                                login_responses += 1;
                                received_count += 1;
                                eprintln!("[HARNESS] Post-login response {}: {} (ID {})",
                                    login_responses, response.packet_name, response.packet_id);
                                self.bedrock_received.push(response);
                            }
                            _ => break, // Timeout or error, move on
                        }
                    }
                    eprintln!("[HARNESS] Collected {} post-login responses", login_responses);
                }

                // After ResourcePackClientResponse with COMPLETED status (0x04), Geyserite connects to the Java server
                // (NOT after HAVE_ALL_PACKS status (0x03) - that just means "I have all packs")
                // ResourcePackClientResponse packet format: [status byte][pack IDs...]
                // Status 0x03 = HAVE_ALL_PACKS, 0x04 = COMPLETED
                let is_resource_pack_response = entry.packet_name.contains("ResourcePackClientResponse")
                    || entry.packet_id == 8;

                // Check if this is the COMPLETED status (0x04) which triggers Java connection
                let is_completed_status = if is_resource_pack_response {
                    // Try raw bytes first, then payload bytes
                    let data_bytes = entry.data.as_raw_bytes()
                        .map(|b| b.to_vec())
                        .or_else(|| entry.get_payload_bytes());

                    if let Some(data) = data_bytes {
                        let status = data.first().copied();
                        eprintln!(
                            "[HARNESS] ResourcePackClientResponse: status={:?}, data={:02x?}",
                            status, &data[..data.len().min(10)]
                        );
                        status == Some(0x04)
                    } else {
                        eprintln!("[HARNESS] ResourcePackClientResponse: no data available");
                        false
                    }
                } else {
                    false
                };

                eprintln!("[HARNESS] is_completed_status={}, java_session.is_none()={}",
                    is_completed_status, java_session.is_none());

                if is_completed_status && java_session.is_none() {
                    eprintln!("[HARNESS] Sent ResourcePackClientResponse COMPLETED, waiting for Java connection...");

                    // Wait a bit for Geyserite to process and connect to Java
                    sleep(Duration::from_millis(500)).await;

                    // Accept connection from Geyserite to mock Java server
                    match timeout(
                        Duration::from_secs(10),
                        mock_java.accept_connection(),
                    )
                    .await
                    {
                        Ok(Ok(session)) => {
                            eprintln!("[HARNESS] Java connection accepted from Geyserite");

                            // Spawn task to handle Java packets
                            let session_clone = session.clone();
                            let handle = tokio::spawn(async move {
                                let result = session_clone.handle_packets().await;
                                eprintln!("[HARNESS] Java handler finished: {:?}", result);
                                result
                            });

                            java_session = Some(session);
                            java_handle = Some(handle);

                            eprintln!("[HARNESS] Java connection established, handler spawned");
                        }
                        Ok(Err(e)) => {
                            tracing::warn!("Java connection failed: {:?}", e);
                            errors.push(format!("Java connection failed: {:?}", e));
                        }
                        Err(_) => {
                            tracing::warn!("Java connection timeout - Geyserite may not have connected");
                            // Continue anyway - some packets can be replayed without Java
                        }
                    }
                }

                // Delay between packets to allow processing
                // Longer delay after resource pack COMPLETED response to allow Java connection setup
                if is_completed_status {
                    tracing::info!("Waiting for Java connection to stabilize...");
                    sleep(Duration::from_millis(500)).await;
                } else {
                    sleep(Duration::from_millis(10)).await;
                }

                // Try to receive any pending responses
                while let Some(response) = mock_bedrock.try_receive_packet().await {
                    received_count += 1;
                    self.bedrock_received.push(response);
                }
            } else {
                tracing::warn!(
                    "Skipping packet {} - no raw bytes in capture",
                    entry.packet_name
                );
            }
        }

        // Wait for Geyserite to process and send remaining responses
        // The spawn sequence takes time - Geyserite needs to:
        // 1. Process ResourcePackClientResponse
        // 2. Connect to Java server and complete login/configuration
        // 3. Send packets to Bedrock client
        // Wait for Java handler to finish or timeout, collecting packets throughout
        eprintln!("[HARNESS] All C→P packets sent, waiting for Java handler and collecting responses...");

        let collection_start = std::time::Instant::now();
        let collection_timeout = Duration::from_secs(180); // 3 minutes max
        let mut java_handler_done = false;

        while collection_start.elapsed() < collection_timeout {
            // Check if Java handler is done (non-blocking)
            if let Some(ref mut handle) = java_handle {
                if !java_handler_done {
                    match tokio::time::timeout(Duration::from_millis(1), &mut *handle).await {
                        Ok(result) => {
                            eprintln!("[HARNESS] Java handler completed: {:?}", result);
                            java_handler_done = true;
                        }
                        Err(_) => {
                            // Still running, continue collecting
                        }
                    }
                }
            } else {
                java_handler_done = true;
            }

            // Try to receive a packet with a short timeout
            match timeout(Duration::from_millis(100), mock_bedrock.receive_packet()).await {
                Ok(Ok(pkt)) => {
                    received_count += 1;
                    let pkt_name = pkt.packet_name.clone();
                    self.bedrock_received.push(pkt);
                    if received_count % 100 == 0 || received_count <= 10 {
                        eprintln!("[HARNESS] Collected response {}: {}", received_count, pkt_name);
                    }
                }
                Ok(Err(e)) => {
                    // Connection error
                    eprintln!("[HARNESS] Error receiving packet: {:?}", e);
                    break;
                }
                Err(_) => {
                    // Timeout - no packet available right now
                    // Only stop if Java handler is done AND we've had significant idle time
                    if java_handler_done {
                        // Extra wait after Java handler finishes to catch remaining packets
                        let mut extra_idle = 0;
                        loop {
                            match timeout(Duration::from_millis(500), mock_bedrock.receive_packet()).await {
                                Ok(Ok(pkt)) => {
                                    received_count += 1;
                                    self.bedrock_received.push(pkt);
                                    extra_idle = 0; // Reset on receive
                                }
                                Ok(Err(_)) => break,
                                Err(_) => {
                                    extra_idle += 1;
                                    if extra_idle >= 10 { // 5 seconds of idle after Java done
                                        break;
                                    }
                                }
                            }
                        }
                        eprintln!("[HARNESS] Java handler done, collected remaining packets");
                        break;
                    }
                }
            }

            // Log progress periodically
            let elapsed = collection_start.elapsed().as_secs();
            if elapsed > 0 && elapsed % 10 == 0 {
                let queued = mock_java.pending_response_count();
                eprintln!("[HARNESS] Progress: {} received, {} Java packets remaining, {:?} elapsed",
                    received_count, queued, collection_start.elapsed());
            }
        }

        eprintln!("[HARNESS] Collected {} P→C responses in {:?}", received_count, collection_start.elapsed());

        // Get Java packets received by mock server
        self.java_received = mock_java.received_packets();

        // Handle Java handler if it's still running after timeout
        if let Some(handle) = java_handle {
            if !java_handler_done {
                eprintln!("[HARNESS] Java handler timed out after {:?}, aborting...", collection_timeout);
                handle.abort();
            }
        }

        Ok(ReplayResult {
            packets_sent: sent_count,
            packets_received: received_count,
            bedrock_received: self.bedrock_received.clone(),
            java_received: self.java_received.clone(),
            errors,
        })
    }

    /// Compare replay results against reference capture
    pub fn compare(&self) -> CompareResult {
        let comparator = Comparator::with_config(self.config.compare_config.clone());

        // Compare P→C (Bedrock responses)
        let expected_bedrock = self.reference.proxy_to_client();
        let expected_entries: Vec<CaptureEntry> = expected_bedrock.iter().map(|e| (*e).clone()).collect();

        comparator.compare_entries(&expected_entries, &self.bedrock_received)
    }

    /// Replay and compare in one operation
    pub async fn replay_and_compare(&mut self) -> HarnessResult<TestResult> {
        let replay_result = self.replay().await?;
        let compare_result = self.compare();

        Ok(TestResult {
            replay: replay_result,
            comparison: compare_result,
        })
    }

    /// Shutdown the test harness
    pub async fn shutdown(&mut self) {
        // Disconnect Bedrock client
        if let Some(ref mut client) = self.mock_bedrock {
            client.disconnect().await;
        }

        // Kill Geyserite process and capture output
        if let Some(ref mut process) = self.geyserite_process {
            let _ = process.kill();

            // Try to read stdout/stderr for debugging - get LAST 100 lines
            if let Some(stdout) = process.stdout.take() {
                let all_lines: Vec<_> = std::io::BufRead::lines(std::io::BufReader::new(stdout))
                    .filter_map(|l| l.ok())
                    .collect();
                let skip = all_lines.len().saturating_sub(100);
                let output: Vec<_> = all_lines.into_iter().skip(skip).collect();
                if !output.is_empty() {
                    eprintln!("\n=== Geyserite stdout (last {} lines of total) ===", output.len());
                    for line in &output {
                        eprintln!("{}", line);
                    }
                }
            }
            if let Some(stderr) = process.stderr.take() {
                let all_lines: Vec<_> = std::io::BufRead::lines(std::io::BufReader::new(stderr))
                    .filter_map(|l| l.ok())
                    .collect();
                let skip = all_lines.len().saturating_sub(100);
                let output: Vec<_> = all_lines.into_iter().skip(skip).collect();
                if !output.is_empty() {
                    eprintln!("\n=== Geyserite stderr (last {} lines of total) ===", output.len());
                    for line in &output {
                        eprintln!("{}", line);
                    }
                }
            }
        }

        tracing::info!("Test harness shutdown complete");
    }

    /// Get reference capture
    pub fn reference(&self) -> &Capture {
        &self.reference
    }

    /// Get Bedrock packets received during replay
    pub fn bedrock_received(&self) -> &[CaptureEntry] {
        &self.bedrock_received
    }

    /// Get Java packets received by mock server
    pub fn java_received(&self) -> &[CaptureEntry] {
        &self.java_received
    }
}

impl Drop for TestHarness {
    fn drop(&mut self) {
        // Clean up Geyserite process
        if let Some(ref mut process) = self.geyserite_process {
            let _ = process.kill();
        }
    }
}

/// Result of packet replay
#[derive(Debug, Clone)]
pub struct ReplayResult {
    /// Number of packets sent to Geyserite
    pub packets_sent: usize,
    /// Number of responses received from Geyserite
    pub packets_received: usize,
    /// Bedrock packets received (P→C)
    pub bedrock_received: Vec<CaptureEntry>,
    /// Java packets received by mock server (P→S)
    pub java_received: Vec<CaptureEntry>,
    /// Errors encountered during replay
    pub errors: Vec<String>,
}

impl ReplayResult {
    /// Check if replay completed without errors
    pub fn is_successful(&self) -> bool {
        self.errors.is_empty()
    }

    /// Check if any packets were exchanged
    pub fn has_traffic(&self) -> bool {
        self.packets_sent > 0 || self.packets_received > 0
    }
}

/// Combined test result (replay + comparison)
#[derive(Debug, Clone)]
pub struct TestResult {
    /// Replay result
    pub replay: ReplayResult,
    /// Comparison result
    pub comparison: CompareResult,
}

impl TestResult {
    /// Check if test passed (replay successful and packets match)
    pub fn passed(&self) -> bool {
        self.replay.is_successful() && self.comparison.all_match()
    }

    /// Get summary string
    pub fn summary(&self) -> String {
        let status = if self.passed() { "PASS" } else { "FAIL" };
        format!(
            "[{}] Sent: {}, Received: {}, Matches: {}/{} ({:.1}%), Errors: {}",
            status,
            self.replay.packets_sent,
            self.replay.packets_received,
            self.comparison.matches,
            self.comparison.reference_count,
            self.comparison.match_percentage(),
            self.replay.errors.len()
        )
    }
}

/// Builder for constructing test harness with custom configuration
pub struct TestHarnessBuilder {
    config: TestHarnessConfig,
    capture: Option<Capture>,
}

impl TestHarnessBuilder {
    /// Create a new builder with default configuration
    pub fn new() -> Self {
        Self {
            config: TestHarnessConfig::default(),
            capture: None,
        }
    }

    /// Set the reference capture
    pub fn capture(mut self, capture: Capture) -> Self {
        self.capture = Some(capture);
        self
    }

    /// Load capture from file
    pub async fn capture_file<P: AsRef<Path>>(mut self, path: P) -> HarnessResult<Self> {
        self.capture = Some(Capture::load(path).await?);
        Ok(self)
    }

    /// Set Geyserite binary path
    pub fn geyserite_binary(mut self, path: impl Into<String>) -> Self {
        self.config.geyserite_binary = path.into();
        self
    }

    /// Set Geyserite config file
    pub fn geyserite_config(mut self, path: impl Into<String>) -> Self {
        self.config.geyserite_config = path.into();
        self
    }

    /// Set Bedrock port
    pub fn bedrock_port(mut self, port: u16) -> Self {
        self.config.bedrock_port = port;
        self
    }

    /// Set Java port
    pub fn java_port(mut self, port: u16) -> Self {
        self.config.java_port = port;
        self
    }

    /// Set timeout
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.config.timeout = timeout;
        self
    }

    /// Set comparison config
    pub fn compare_config(mut self, config: CompareConfig) -> Self {
        self.config.compare_config = config;
        self
    }

    /// Build the test harness
    pub fn build(self) -> HarnessResult<TestHarness> {
        let capture = self
            .capture
            .ok_or_else(|| HarnessError::ConfigError("No capture provided".to_string()))?;

        Ok(TestHarness::from_capture(capture, self.config))
    }
}

impl Default for TestHarnessBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Simple assertion helpers for tests
pub mod assertions {
    use super::*;

    /// Assert that a capture contains a specific packet
    pub fn assert_contains_packet(capture: &Capture, packet_name: &str) {
        assert!(
            capture.contains_packet(packet_name),
            "Expected capture to contain packet '{}', but it was not found.\nFound packets: {:?}",
            packet_name,
            capture.unique_packet_names()
        );
    }

    /// Assert that spawn sequence is complete
    pub fn assert_spawn_complete(capture: &Capture) {
        let result = crate::comparator::check_spawn_sequence(capture);
        assert!(
            result.complete,
            "Spawn sequence incomplete. Missing packets: {:?}",
            result.missing_packets
        );
    }

    /// Assert that SetLocalPlayerAsInitialized was received
    pub fn assert_has_set_local_player_initialized(capture: &Capture) {
        let result = crate::comparator::check_spawn_sequence(capture);
        assert!(
            result.has_set_local_player_initialized,
            "SetLocalPlayerAsInitialized packet not found in capture"
        );
    }

    /// Assert test result passed
    pub fn assert_test_passed(result: &TestResult) {
        assert!(
            result.passed(),
            "Test failed: {}\nDivergences: {:?}\nErrors: {:?}",
            result.summary(),
            result.comparison.divergences,
            result.replay.errors
        );
    }

    /// Assert comparison result matches
    pub fn assert_packets_match(result: &CompareResult) {
        assert!(
            result.all_match(),
            "Packets don't match: {}\nMissing: {:?}\nExtra: {:?}",
            result.summary(),
            result.missing_packets,
            result.extra_packets
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_harness_builder() {
        let capture = Capture::new();
        let harness = TestHarnessBuilder::new()
            .capture(capture)
            .bedrock_port(19999)
            .java_port(25566)
            .build();

        assert!(harness.is_ok());
    }

    #[test]
    fn test_harness_builder_no_capture() {
        let harness = TestHarnessBuilder::new().build();
        assert!(harness.is_err());
    }
}
