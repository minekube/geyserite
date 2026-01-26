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

        // Load responses from capture (S→P packets)
        mock_java.load_responses_from_capture(&self.reference);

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

        // Build Geyserite with test configuration
        // For now, we'll use cargo run - in production this would be a pre-built binary
        let process = Command::new(&self.config.geyserite_binary)
            .args([
                "run",
                "-p",
                "geyserite-standalone",
                "--",
                "--config",
                &self.config.geyserite_config,
            ])
            .env("GEYSERITE_JAVA_PORT", java_port.to_string())
            .env("GEYSERITE_BEDROCK_PORT", self.config.bedrock_port.to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| HarnessError::MockServerError(format!("Failed to start Geyserite: {}", e)))?;

        self.geyserite_process = Some(process);

        // Wait for Geyserite to start listening
        sleep(Duration::from_secs(2)).await;

        tracing::info!("Geyserite started on port {}", self.config.bedrock_port);
        Ok(())
    }

    /// Connect mock Bedrock client to Geyserite
    pub async fn connect_bedrock(&mut self) -> HarnessResult<()> {
        let addr: SocketAddr = format!("127.0.0.1:{}", self.config.bedrock_port)
            .parse()
            .map_err(|e| HarnessError::ConfigError(format!("Invalid address: {}", e)))?;

        let bedrock_config = MockBedrockConfig::default();
        let mut client = MockBedrockClient::new(addr, bedrock_config).await?;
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

        // Accept connection from Geyserite to mock Java server
        let java_session = timeout(
            Duration::from_secs(10),
            mock_java.accept_connection(),
        )
        .await
        .map_err(|_| HarnessError::Timeout {
            operation: "Java connection accept".to_string(),
        })??;

        // Spawn task to handle Java packets
        let java_session_clone = java_session.clone();
        let java_handle = tokio::spawn(async move {
            java_session_clone.handle_packets().await
        });

        // Send each client packet
        for (i, entry) in client_packets.iter().enumerate() {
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

                // Small delay between packets to allow processing
                sleep(Duration::from_millis(10)).await;

                // Try to receive any pending responses
                while let Some(response) = mock_bedrock.try_receive_packet() {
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

        // Wait a bit for any remaining responses
        sleep(Duration::from_millis(500)).await;

        // Collect remaining responses
        while let Ok(response) = timeout(Duration::from_millis(100), mock_bedrock.receive_packet()).await {
            if let Ok(pkt) = response {
                received_count += 1;
                self.bedrock_received.push(pkt);
            }
        }

        // Get Java packets received by mock server
        self.java_received = mock_java.received_packets();

        // Abort Java handler
        java_handle.abort();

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

        // Kill Geyserite process
        if let Some(ref mut process) = self.geyserite_process {
            let _ = process.kill();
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
