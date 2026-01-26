//! Process management for test harness
//!
//! Manages Java Geyser, Paper server, and Geyserite processes for testing.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tokio::time::sleep;
use tracing::{info, warn, error};

use crate::error::{HarnessError, HarnessResult};

/// Project root directory
fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

/// Java Geyser process with instrumentation
pub struct JavaGeyserProcess {
    process: Child,
    port: u16,
    capture_dir: PathBuf,
}

impl JavaGeyserProcess {
    /// Start Java Geyser with packet capture instrumentation
    pub async fn start(bedrock_port: u16, java_server_port: u16) -> HarnessResult<Self> {
        let root = project_root();
        let geyser_jar = root.join("upstream/GeyserMC/Geyser/bootstrap/standalone/build/libs")
            .read_dir()
            .ok()
            .and_then(|mut d| d.find(|e| {
                e.as_ref().ok()
                    .map(|e| e.file_name().to_string_lossy().contains("Geyser-Standalone"))
                    .unwrap_or(false)
            }))
            .and_then(|e| e.ok())
            .map(|e| e.path());

        let geyser_jar = geyser_jar.ok_or_else(|| {
            HarnessError::ProcessStart("Java Geyser JAR not found. Build with: cd upstream/GeyserMC/Geyser && ./gradlew build".into())
        })?;

        let agent_jar = root.join("upstream/java-instrumentation/target/packet-capture-agent.jar");
        if !agent_jar.exists() {
            return Err(HarnessError::ProcessStart(
                "Instrumentation agent not found. Build with: cd upstream/java-instrumentation && mvn package".into()
            ));
        }

        let capture_dir = root.join("captures/java-geyser-test");
        std::fs::create_dir_all(&capture_dir)?;

        // Create temporary config for Java Geyser
        let config_path = capture_dir.join("config.yml");
        let config_content = format!(r#"
bedrock:
  port: {}
  motd1: "Test Geyser"
  motd2: "Packet Capture"

remote:
  address: 127.0.0.1
  port: {}
  auth-type: offline
"#, bedrock_port, java_server_port);
        std::fs::write(&config_path, config_content)?;

        info!("Starting Java Geyser on port {} with capture...", bedrock_port);

        let process = Command::new("java")
            .arg(format!("-javaagent:{}={}", agent_jar.display(), capture_dir.display()))
            .arg("-jar")
            .arg(&geyser_jar)
            .arg("--config")
            .arg(&config_path)
            .current_dir(&capture_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| HarnessError::ProcessStart(format!("Failed to start Java Geyser: {}", e)))?;

        // Wait for Geyser to start
        sleep(Duration::from_secs(10)).await;

        Ok(Self {
            process,
            port: bedrock_port,
            capture_dir,
        })
    }

    /// Get the Bedrock port
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Get the capture directory
    pub fn capture_dir(&self) -> &Path {
        &self.capture_dir
    }

    /// Get the latest capture file
    pub fn latest_capture(&self) -> Option<PathBuf> {
        let mut files: Vec<_> = std::fs::read_dir(&self.capture_dir)
            .ok()?
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name().to_string_lossy().ends_with(".jsonl")
            })
            .collect();

        files.sort_by(|a, b| {
            let a_time = a.metadata().and_then(|m| m.modified()).ok();
            let b_time = b.metadata().and_then(|m| m.modified()).ok();
            b_time.cmp(&a_time)
        });

        files.first().map(|e| e.path())
    }

    /// Stop the process
    pub fn stop(&mut self) -> HarnessResult<()> {
        info!("Stopping Java Geyser...");
        self.process.kill()
            .map_err(|e| HarnessError::ProcessStop(format!("Failed to stop Java Geyser: {}", e)))?;
        Ok(())
    }
}

impl Drop for JavaGeyserProcess {
    fn drop(&mut self) {
        let _ = self.process.kill();
    }
}

/// Paper server process
pub struct PaperServerProcess {
    process: Child,
    port: u16,
}

impl PaperServerProcess {
    /// Start Paper server
    pub async fn start(port: u16) -> HarnessResult<Self> {
        let root = project_root();
        let server_dir = root.join("minecraft-server");

        if !server_dir.exists() {
            return Err(HarnessError::ProcessStart(
                "minecraft-server directory not found".into()
            ));
        }

        // Find paper jar
        let paper_jar = server_dir.read_dir()
            .ok()
            .and_then(|mut d| d.find(|e| {
                e.as_ref().ok()
                    .map(|e| e.file_name().to_string_lossy().starts_with("paper-"))
                    .unwrap_or(false)
            }))
            .and_then(|e| e.ok())
            .map(|e| e.path());

        let paper_jar = paper_jar.ok_or_else(|| {
            HarnessError::ProcessStart("Paper JAR not found in minecraft-server/".into())
        })?;

        // Update server.properties with correct port
        let props_path = server_dir.join("server.properties");
        if props_path.exists() {
            let content = std::fs::read_to_string(&props_path)?;
            let new_content = content.lines()
                .map(|line| {
                    if line.starts_with("server-port=") {
                        format!("server-port={}", port)
                    } else {
                        line.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            std::fs::write(&props_path, new_content)?;
        }

        info!("Starting Paper server on port {}...", port);

        let process = Command::new("java")
            .arg("-Xmx2G")
            .arg("-jar")
            .arg(&paper_jar)
            .arg("--nogui")
            .current_dir(&server_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| HarnessError::ProcessStart(format!("Failed to start Paper: {}", e)))?;

        // Wait for server to start
        sleep(Duration::from_secs(30)).await;

        Ok(Self { process, port })
    }

    /// Get the server port
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Stop the server
    pub fn stop(&mut self) -> HarnessResult<()> {
        info!("Stopping Paper server...");
        self.process.kill()
            .map_err(|e| HarnessError::ProcessStop(format!("Failed to stop Paper: {}", e)))?;
        Ok(())
    }
}

impl Drop for PaperServerProcess {
    fn drop(&mut self) {
        let _ = self.process.kill();
    }
}

/// Geyserite process
pub struct GeyseriteProcess {
    process: Child,
    port: u16,
    capture_dir: PathBuf,
}

impl GeyseriteProcess {
    /// Start Geyserite with packet capture
    pub async fn start(bedrock_port: u16, java_server_port: u16) -> HarnessResult<Self> {
        let root = project_root();
        let capture_dir = root.join("captures/geyserite-test");
        std::fs::create_dir_all(&capture_dir)?;

        // Create config for Geyserite
        let config_path = capture_dir.join("config.yml");
        let config_content = format!(r#"bedrock:
  address: 0.0.0.0:{}
  motd1: "Test Geyserite"
  motd2: "Packet Capture"
  server_name: "Geyserite Test"

remote:
  address: 127.0.0.1
  port: {}
  auth-type: offline

advanced:
  bedrock:
    validate-bedrock-login: false
"#, bedrock_port, java_server_port);
        std::fs::write(&config_path, config_content)?;

        info!("Starting Geyserite on port {} with capture...", bedrock_port);

        let process = Command::new("cargo")
            .arg("run")
            .arg("-p")
            .arg("geyserite-standalone")
            .arg("--")
            .arg("--config")
            .arg(&config_path)
            .current_dir(&root)
            .env("RUST_LOG", "debug,rak_rs=warn")
            .stdout(Stdio::inherit()) // Show Geyserite output for debugging
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| HarnessError::ProcessStart(format!("Failed to start Geyserite: {}", e)))?;

        Ok(Self {
            process,
            port: bedrock_port,
            capture_dir,
        })
    }

    /// Wait for Geyserite to be ready (responds to RakNet ping)
    pub async fn wait_for_ready(&self, timeout: Duration) -> HarnessResult<()> {
        let addr: std::net::SocketAddr = format!("127.0.0.1:{}", self.port)
            .parse()
            .map_err(|e| HarnessError::ConfigError(format!("Invalid address: {}", e)))?;

        let start = std::time::Instant::now();

        while start.elapsed() < timeout {
            // Try a UDP socket to see if port is reachable
            if let Ok(sock) = tokio::net::UdpSocket::bind("0.0.0.0:0").await {
                // Send a RakNet ping packet (UnconnectedPing = 0x01)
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
                            info!("Geyserite is ready (responded to ping after {:?})", start.elapsed());
                            return Ok(());
                        }
                        _ => {
                            // No response yet, keep waiting
                        }
                    }
                }
            }

            sleep(Duration::from_millis(500)).await;
        }

        Err(HarnessError::Timeout {
            operation: format!("Geyserite startup (waited {:?})", timeout),
        })
    }

    /// Get the Bedrock port
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Get the capture directory
    pub fn capture_dir(&self) -> &Path {
        &self.capture_dir
    }

    /// Get the latest capture file
    pub fn latest_capture(&self) -> Option<PathBuf> {
        let mut files: Vec<_> = std::fs::read_dir(&self.capture_dir)
            .ok()?
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name().to_string_lossy().ends_with(".jsonl")
            })
            .collect();

        files.sort_by(|a, b| {
            let a_time = a.metadata().and_then(|m| m.modified()).ok();
            let b_time = b.metadata().and_then(|m| m.modified()).ok();
            b_time.cmp(&a_time)
        });

        files.first().map(|e| e.path())
    }

    /// Stop the process (sync)
    pub fn stop_sync(&mut self) -> HarnessResult<()> {
        info!("Stopping Geyserite...");
        self.process.kill()
            .map_err(|e| HarnessError::ProcessStop(format!("Failed to stop Geyserite: {}", e)))?;
        Ok(())
    }

    /// Stop the process (async)
    pub async fn stop(&mut self) -> HarnessResult<()> {
        self.stop_sync()
    }
}

impl Drop for GeyseriteProcess {
    fn drop(&mut self) {
        let _ = self.process.kill();
    }
}

/// Test environment with all processes
pub struct TestEnvironment {
    paper: Option<PaperServerProcess>,
    java_geyser: Option<JavaGeyserProcess>,
    geyserite: Option<GeyseriteProcess>,
}

impl TestEnvironment {
    /// Create a new test environment
    pub fn new() -> Self {
        Self {
            paper: None,
            java_geyser: None,
            geyserite: None,
        }
    }

    /// Start Paper server
    pub async fn start_paper(&mut self, port: u16) -> HarnessResult<()> {
        self.paper = Some(PaperServerProcess::start(port).await?);
        Ok(())
    }

    /// Start Java Geyser
    pub async fn start_java_geyser(&mut self, bedrock_port: u16, java_port: u16) -> HarnessResult<()> {
        self.java_geyser = Some(JavaGeyserProcess::start(bedrock_port, java_port).await?);
        Ok(())
    }

    /// Start Geyserite
    pub async fn start_geyserite(&mut self, bedrock_port: u16, java_port: u16) -> HarnessResult<()> {
        self.geyserite = Some(GeyseriteProcess::start(bedrock_port, java_port).await?);
        Ok(())
    }

    /// Get Java Geyser capture
    pub fn java_geyser_capture(&self) -> Option<PathBuf> {
        self.java_geyser.as_ref().and_then(|g| g.latest_capture())
    }

    /// Get Geyserite capture
    pub fn geyserite_capture(&self) -> Option<PathBuf> {
        self.geyserite.as_ref().and_then(|g| g.latest_capture())
    }

    /// Stop all processes
    pub fn stop_all(&mut self) {
        if let Some(ref mut g) = self.geyserite {
            let _ = g.stop();
        }
        if let Some(ref mut g) = self.java_geyser {
            let _ = g.stop();
        }
        if let Some(ref mut p) = self.paper {
            let _ = p.stop();
        }
    }
}

impl Default for TestEnvironment {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TestEnvironment {
    fn drop(&mut self) {
        self.stop_all();
    }
}
