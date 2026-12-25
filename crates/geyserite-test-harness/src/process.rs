//! The processes the tests need: the proxy under test and the Paper server behind it

use std::net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::{sleep, timeout, Instant};
use tracing::info;

use crate::error::{HarnessError, HarnessResult};

/// The root of the repository
fn repository() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// Java Geyser process with instrumentation
pub struct JavaGeyserProcess {
    process: Child,
    port: u16,
    capture_dir: PathBuf,
}

impl JavaGeyserProcess {
    /// Raw Java instrumentation is disabled until it has a reviewed trace-v2 writer.
    pub async fn start(_bedrock_port: u16, _java_server_port: u16) -> HarnessResult<Self> {
        Err(HarnessError::ProcessStart(
            "legacy Java packet capture is disabled by CAPTURE_ARTIFACT_POLICY.md".into(),
        ))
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

#[cfg(test)]
mod java_capture_policy_tests {
    use super::JavaGeyserProcess;

    #[tokio::test]
    async fn java_capture_process_fails_before_startup() {
        let error = match JavaGeyserProcess::start(19132, 25565).await {
            Ok(_) => panic!("legacy raw capture must be disabled"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("CAPTURE_ARTIFACT_POLICY.md"));
    }
}

impl Drop for JavaGeyserProcess {
    fn drop(&mut self) {
        let _ = self.process.kill();
    }
}

/// One of the Paper servers of `e2e/docker-compose.yml`. With another name and other ports, several
/// checkouts can test at the same time.
#[derive(Debug, Clone, Copy)]
pub struct PaperServer {
    service: &'static str,
    container: (&'static str, &'static str),
    port: (&'static str, u16),
    console: (&'static str, u16),
}

impl PaperServer {
    pub const LIVE: Self = Self {
        service: "paper-live",
        container: ("GEYSERITE_LIVE_PAPER_NAME", "geyserite-e2e-paper"),
        port: ("GEYSERITE_LIVE_PAPER_PORT", 25580),
        console: ("GEYSERITE_LIVE_RCON_PORT", 25581),
    };
    /// Its world shows every block there is
    pub const COMPARE: Self = Self {
        service: "paper-compare",
        container: ("GEYSERITE_COMPARE_PAPER_NAME", "geyserite-compare-paper"),
        port: ("GEYSERITE_COMPARE_PAPER_PORT", 25582),
        console: ("GEYSERITE_COMPARE_RCON_PORT", 25583),
    };

    /// With another name and other ports, several checkouts can test at the same time.
    fn container(&self) -> String {
        let (variable, default) = self.container;
        std::env::var(variable).unwrap_or_else(|_| default.to_owned())
    }
}

/// The first start downloads the server
const PAPER_PATIENCE: Duration = Duration::from_secs(300);
const PROXY_PATIENCE: Duration = Duration::from_secs(60);

/// The Paper server of `e2e/docker-compose.yml` with its console
pub struct Paper {
    pub port: u16,
    container: String,
    console: Mutex<TcpStream>,
}

impl Paper {
    /// Starts the server with a new world, or uses the one that runs if it may.
    pub async fn start(server: PaperServer, reuses: bool) -> Result<Self> {
        let port = port_from(server.port.0, server.port.1)?;
        let console = SocketAddr::from((Ipv4Addr::LOCALHOST, port_from(server.console.0, server.console.1)?));
        if !reuses {
            Self::remove(server).await?;
        }
        let compose = repository().join("e2e/docker-compose.yml");
        docker(&["compose", "-p", &server.container(), "-f", &compose.to_string_lossy(), "up", "-d", server.service]).await?;
        let deadline = Instant::now() + PAPER_PATIENCE;
        loop {
            // The console opens after the world is loaded
            match Self::log_in(console).await {
                Ok(console) => return Ok(Self { port, container: server.container(), console: Mutex::new(console) }),
                Err(error) if Instant::now() > deadline => {
                    return Err(error.context(format!("Paper is not ready after {PAPER_PATIENCE:?}")));
                }
                Err(_) => sleep(Duration::from_millis(250)).await,
            }
        }
    }

    pub async fn remove(server: PaperServer) -> Result<()> {
        docker(&["rm", "-f", &server.container()]).await
    }

    /// Adds functions to the server, which run thousands of commands in one tick.
    pub async fn add_functions(&self, functions: &[(String, String)]) -> Result<()> {
        const DATAPACK: &str = "/data/world/datapacks/live";
        const ABOUT: &str = r#"{"pack":{"description":"Functions of the tests","min_format":94,"max_format":1000}}"#;
        // Tells when the server has read them
        let ready = format!("ready_{}", uuid::Uuid::new_v4().simple());
        self.write(&format!("{DATAPACK}/pack.mcmeta"), ABOUT).await?;
        for (name, commands) in
            functions.iter().map(|(name, commands)| (name, commands.as_str())).chain([(&ready, "return 1")])
        {
            self.write(&format!("{DATAPACK}/data/live/function/{name}.mcfunction"), commands).await?;
        }
        self.run("minecraft:reload").await?;
        let deadline = Instant::now() + Duration::from_secs(30);
        while !self.run(&format!("function live:{ready}")).await?.contains("returned 1") {
            ensure!(Instant::now() < deadline, "the server does not load the functions");
            sleep(Duration::from_millis(100)).await;
        }
        Ok(())
    }

    async fn write(&self, file: &str, content: &str) -> Result<()> {
        let script = r#"mkdir -p "$(dirname "$1")" && cat > "$1""#;
        let mut docker = Command::new("docker")
            .args(["exec", "-i", "-u", "1000", &self.container, "sh", "-c", script, "sh", file])
            .stdin(Stdio::piped())
            .spawn()
            .context("docker can not be started")?;
        docker.stdin.take().context("no input")?.write_all(content.as_bytes()).await?;
        ensure!(docker.wait().await?.success(), "{file} can not be written in {}", self.container);
        Ok(())
    }

    /// Runs a command in the console and returns what it says.
    pub async fn run(&self, command: &str) -> Result<String> {
        const COMMAND: i32 = 2;
        let mut console = self.console.lock().await;
        let (_, answer) = timeout(Duration::from_secs(10), exchange(&mut console, COMMAND, command))
            .await
            .map_err(anyhow::Error::from)
            .and_then(|answer| answer)
            .with_context(|| format!("Paper does not answer to: {command}"))?;
        Ok(answer)
    }

    async fn log_in(address: SocketAddr) -> Result<TcpStream> {
        const LOGIN: i32 = 3;
        let login = async {
            let mut console = TcpStream::connect(address).await?;
            let (id, _) = exchange(&mut console, LOGIN, "geyserite-e2e").await?;
            ensure!(id != -1, "the console does not take the password");
            Ok(console)
        };
        timeout(Duration::from_secs(5), login).await?
    }
}

/// The server splits longer ones, by their characters
const LONGEST_ANSWER: usize = 4096;

/// Sends a packet of the RCON protocol and reads the answer.
async fn exchange(console: &mut TcpStream, kind: i32, body: &str) -> Result<(i32, String)> {
    let mut packet = Vec::new();
    packet.extend(i32::try_from(body.len() + 10)?.to_le_bytes());
    packet.extend(1i32.to_le_bytes());
    packet.extend(kind.to_le_bytes());
    packet.extend(body.as_bytes());
    packet.extend([0, 0]);
    console.write_all(&packet).await?;
    let (id, mut answer) = read_answer(console).await?;
    if answer.len() < LONGEST_ANSWER {
        return Ok((id, String::from_utf8_lossy(&answer).into_owned()));
    }
    // There may be more of it. The server answers in order, so what comes next says when it is over.
    const END: i32 = 2;
    let mut end = Vec::new();
    for number in [10, END, 0] {
        end.extend(number.to_le_bytes());
    }
    end.extend([0, 0]);
    console.write_all(&end).await?;
    loop {
        match read_answer(console).await? {
            (END, _) => return Ok((id, String::from_utf8_lossy(&answer).into_owned())),
            (_, more) => answer.extend(more),
        }
    }
}

async fn read_answer(console: &mut TcpStream) -> Result<(i32, Vec<u8>)> {
    let length = usize::try_from(console.read_i32_le().await?)?;
    ensure!((10..=4 * LONGEST_ANSWER).contains(&length), "the console sends an answer of {length} bytes");
    let mut answer = vec![0; length];
    console.read_exact(&mut answer).await?;
    let id = i32::from_le_bytes([answer[0], answer[1], answer[2], answer[3]]);
    Ok((id, answer[8..length - 2].to_vec()))
}

async fn docker(arguments: &[&str]) -> Result<()> {
    let output = Command::new("docker").args(arguments).output().await.context("docker can not be started")?;
    let command = arguments.join(" ");
    ensure!(output.status.success(), "docker {command}: {}", String::from_utf8_lossy(&output.stderr).trim());
    Ok(())
}

fn port_from(variable: &str, default: u16) -> Result<u16> {
    match std::env::var(variable) {
        Ok(port) => port.parse().with_context(|| format!("{variable} is not a port")),
        Err(_) => Ok(default),
    }
}

/// The proxy of this checkout, built like the tests, or the one of `GEYSERITE_BIN`
pub fn proxy_binary() -> Result<PathBuf> {
    if let Some(binary) = std::env::var_os("GEYSERITE_BIN") {
        return Ok(binary.into());
    }
    let mut build = std::process::Command::new(env!("CARGO"));
    build.args(["build", "-p", "geyserite-standalone"]);
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    build.current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    ensure!(build.status()?.success(), "the proxy can not be built");
    // The tests are somewhere below <target>/<profile>, how deep depends on the version of cargo
    let tests = std::env::current_exe()?;
    let binary = tests.ancestors().map(|directory| directory.join("geyserite")).find(|binary| binary.is_file());
    binary.context("the tests are not in a target directory")
}

/// The proxy under test, in a process of its own
pub struct Geyserite {
    pub address: SocketAddr,
    process: Child,
    log: Arc<std::sync::Mutex<Vec<String>>>,
}

impl Geyserite {
    /// The directory keeps what the proxy downloads for the next time.
    pub async fn start(binary: &Path, directory: &Path, java_port: u16) -> Result<Self> {
        let (port, webrtc_port) = (free_port()?, free_port()?);
        std::fs::create_dir_all(directory)?;
        let config = directory.join("config.yml");
        std::fs::write(
            &config,
            format!(
                "bedrock:
  address: 0.0.0.0:{port}
  transport: both
  webrtc-port: {webrtc_port}
remote:
  address: 127.0.0.1
  port: {java_port}
  auth-type: offline
advanced:
  bedrock:
    validate-bedrock-login: false
"
            ),
        )?;
        let mut process = std::process::Command::new(binary)
            .arg("--config")
            .arg(&config)
            .current_dir(directory)
            .env("RUST_LOG", std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_owned()))
            .env("NO_COLOR", "1")
            // Nobody outside has to know about the tests
            .env("GEYSER_STUN_SERVERS", "")
            // All players come from the same address, and only three may do so within four seconds
            .env("GEYSER_RAK_RATE_LIMITING_DISABLED", "true")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("{} can not be started", binary.display()))?;
        let log = Arc::new(std::sync::Mutex::new(Vec::new()));
        let output = tokio::process::ChildStdout::from_std(process.stdout.take().context("no output")?)?;
        let errors = tokio::process::ChildStderr::from_std(process.stderr.take().context("no errors")?)?;
        tokio::spawn(keep_lines(output, log.clone()));
        tokio::spawn(keep_lines(errors, log.clone()));
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let mut proxy = Self { address, process, log };

        let deadline = Instant::now() + PROXY_PATIENCE;
        while !proxy.log_since(0).iter().any(|line| line.contains("INFO] Done (")) {
            if let Some(status) = proxy.process.try_wait()? {
                bail!("the proxy stops with {status} at the start:\n{}", proxy.log_since(0).join("\n"));
            }
            ensure!(
                Instant::now() < deadline,
                "the proxy does not run after {PROXY_PATIENCE:?}:\n{}",
                proxy.log_since(0).join("\n")
            );
            sleep(Duration::from_millis(50)).await;
        }
        Ok(proxy)
    }

    pub fn save_log(&self, file: &Path) -> Result<()> {
        std::fs::write(file, self.log_since(0).join("\n")).with_context(|| format!("{} can not be written", file.display()))
    }

    /// The lines of the log after the first ones
    pub fn log_since(&self, line: usize) -> Vec<String> {
        self.log.lock().unwrap_or_else(PoisonError::into_inner).get(line..).unwrap_or_default().to_vec()
    }

    pub fn log_length(&self) -> usize {
        self.log.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    pub fn is_running(&mut self) -> Result<bool> {
        Ok(self.process.try_wait()?.is_none())
    }

    /// Files and sockets that are open, where the system tells it
    pub fn open_files(&self) -> Result<usize> {
        Ok(std::fs::read_dir(format!("/proc/{}/fd", self.process.id()))?.count())
    }

    /// The memory in use, in MiB
    pub async fn memory(&self) -> Result<f64> {
        let output = Command::new("ps").args(["-o", "rss=", "-p", &self.process.id().to_string()]).output().await?;
        let kibibytes: f64 = String::from_utf8(output.stdout)?.trim().parse().context("ps does not know the proxy")?;
        Ok(kibibytes / 1024.0)
    }

    /// Stops the proxy as Ctrl+C does and waits until it is gone.
    pub async fn stop(&mut self) -> Result<()> {
        Command::new("kill").args(["-INT", &self.process.id().to_string()]).status().await?;
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(status) = self.process.try_wait()? {
                ensure!(status.success(), "the proxy stops with {status}");
                return Ok(());
            }
            ensure!(Instant::now() < deadline, "the proxy still runs 15 s after it was told to stop");
            sleep(Duration::from_millis(50)).await;
        }
    }
}

impl Drop for Geyserite {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// A build of the Java Geyser
struct JavaBuild {
    url: &'static str,
    sha256: &'static str,
    config_version: i32,
    /// The protocol of the newest Bedrock version it knows
    bedrock: i32,
    /// What it needs in the `bedrock` section for clients that come over RakNet
    transport: &'static str,
}

impl JavaBuild {
    /// The one that speaks to the same Java servers as this checkout
    fn of_this_version() -> Result<Self> {
        match geyserite_protocol_java::MINECRAFT_VERSION {
            "26.2" => Ok(Self {
                url: "https://download.geysermc.org/v2/projects/geyser/versions/2.11.2/builds/1231/downloads/standalone",
                sha256: "555575927aaeb722c62a537c6afbd3db826aa3571c8e2d727f8d1c1a225bd8d9",
                config_version: 7,
                bedrock: 2169,
                transport: "",
            }),
            "26.4" | "26.4.1" => Ok(Self {
                url: "https://download.geysermc.org/v2/projects/geyser/versions/2.13.0/builds/1354/downloads/standalone",
                sha256: "4bf5b58ff1b56508c1df0059f2954d31611305d7f7ca622cbb28bc578206c2be",
                config_version: 12,
                bedrock: 2259,
                // Nobody outside has to know about the tests
                transport: "  transport: both\n  signaling:\n    stun-discovery: false\n",
            }),
            other => bail!("there is no Java Geyser known for Minecraft {other}"),
        }
    }

    fn is(&self, jar: &Path) -> bool {
        use sha2::{Digest, Sha256};
        std::fs::read(jar).is_ok_and(|jar| format!("{:x}", Sha256::digest(jar)) == self.sha256)
    }
}

fn java_geyser_container() -> String {
    std::env::var("GEYSERITE_COMPARE_JAVA_NAME").unwrap_or_else(|_| "geyserite-compare-java".to_owned())
}

/// The original, in a container
pub struct JavaGeyser {
    pub address: SocketAddr,
}

impl JavaGeyser {
    /// The protocol of the newest Bedrock version it knows
    pub fn newest_bedrock() -> Result<i32> {
        Ok(JavaBuild::of_this_version()?.bedrock)
    }

    /// The directory keeps what is downloaded for the next time.
    pub async fn start(directory: &Path, java_port: u16) -> Result<Self> {
        std::fs::create_dir_all(directory)?;
        let build = JavaBuild::of_this_version()?;
        let jar = directory.join("geyser.jar");
        if !build.is(&jar) {
            let file = jar.to_string_lossy();
            let status = Command::new("curl").args(["-fsSL", "-o", &file, build.url]).status().await?;
            ensure!(status.success(), "the Java Geyser can not be downloaded");
            ensure!(build.is(&jar), "{} is not the build this test knows", build.url);
        }
        let JavaBuild { config_version, transport, .. } = build;
        std::fs::write(
            directory.join("config.yml"),
            format!(
                "bedrock:
  address: 0.0.0.0
  port: 19132
{transport}java:
  address: host.docker.internal
  port: {java_port}
  auth-type: offline
advanced:
  bedrock:
    validate-bedrock-login: false
enable-metrics: false
config-version: {config_version}
"
            ),
        )?;
        Self::remove().await?;
        let port = free_port()?;
        let volume = format!("{}:/geyser", directory.canonicalize()?.display());
        let published = format!("127.0.0.1:{port}:19132/udp");
        docker(&[
            "run", "-d", "--name", &java_geyser_container(), "--cpus", "2", "--memory", "1500m", "-v", &volume, "-w", "/geyser",
            "-p", &published, "--add-host", "host.docker.internal:host-gateway",
            // The image of the Paper server, so there is nothing else to download
            "--entrypoint", "java", "itzg/minecraft-server:java25", "-Xmx1g",
            // As for our proxy, all players come from the same address
            "-DGeyser.RakRateLimitingDisabled=true", "-jar", "geyser.jar", "--nogui",
        ])
        .await?;
        let deadline = Instant::now() + PAPER_PATIENCE;
        while !Self::log().await?.contains("! Run /geyser help for help!") {
            ensure!(Instant::now() < deadline, "the Java Geyser does not run:\n{}", Self::log().await?);
            sleep(Duration::from_millis(500)).await;
        }
        Ok(Self { address: SocketAddr::from((Ipv4Addr::LOCALHOST, port)) })
    }

    pub async fn log() -> Result<String> {
        let output = Command::new("docker").args(["logs", &java_geyser_container()]).output().await?;
        Ok(String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned())
    }

    pub async fn remove() -> Result<()> {
        docker(&["rm", "-f", &java_geyser_container()]).await
    }
}

async fn keep_lines(output: impl tokio::io::AsyncRead + Unpin, log: Arc<std::sync::Mutex<Vec<String>>>) {
    let mut lines = BufReader::new(output).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        log.lock().unwrap_or_else(PoisonError::into_inner).push(line);
    }
}

/// A port nobody uses, for UDP and for TCP
fn free_port() -> Result<u16> {
    for _ in 0..100 {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        let port = socket.local_addr()?.port();
        if TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).is_ok() {
            return Ok(port);
        }
    }
    bail!("there is no free port")
}
