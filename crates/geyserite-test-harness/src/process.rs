//! The processes the tests need: the proxy under test and the Paper server behind it

use std::net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::time::{sleep, timeout, Instant};
use tracing::info;

use crate::error::{HarnessError, HarnessResult};

/// Whether the tests play with the Java Geyser, see `e2e/network/java-geyser.sh`
pub fn is_original() -> bool {
    std::env::var_os("GEYSER_JAR").is_some()
}

/// The root of the repository
pub fn repository() -> &'static Path {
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

/// The container of the Paper server. With another name and other ports, several checkouts can test
/// at the same time.
fn paper_container() -> String {
    std::env::var("GEYSERITE_LIVE_PAPER_NAME").unwrap_or_else(|_| "geyserite-e2e-paper".to_owned())
}

/// The first start downloads the server
const PAPER_PATIENCE: Duration = Duration::from_secs(300);
const PROXY_PATIENCE: Duration = Duration::from_secs(60);

/// The Paper server of `e2e/docker-compose.yml` with its console
pub struct Paper {
    pub port: u16,
    console_address: SocketAddr,
    console: tokio::sync::Mutex<TcpStream>,
}

impl Paper {
    /// Starts the server with a new world, or uses the one that runs if it may.
    pub async fn start(reuses: bool) -> Result<Self> {
        let port = port_from("GEYSERITE_LIVE_PAPER_PORT", 25580)?;
        let console = SocketAddr::from((Ipv4Addr::LOCALHOST, port_from("GEYSERITE_LIVE_RCON_PORT", 25581)?));
        if !reuses {
            Self::remove().await?;
        }
        let compose = repository().join("e2e/docker-compose.yml");
        docker(&["compose", "-p", &paper_container(), "-f", &compose.to_string_lossy(), "up", "-d", "paper-live"]).await?;
        Self::wait_for(port, console).await
    }

    /// Waits until a server runs that somebody else started.
    pub async fn wait_for(port: u16, console_address: SocketAddr) -> Result<Self> {
        let console = tokio::sync::Mutex::new(Self::open_console(console_address).await?);
        Ok(Self { port, console_address, console })
    }

    /// Waits until the server runs again after a restart.
    pub async fn is_back(&self) -> Result<()> {
        *self.console.lock().await = Self::open_console(self.console_address).await?;
        Ok(())
    }

    async fn open_console(address: SocketAddr) -> Result<TcpStream> {
        let deadline = Instant::now() + PAPER_PATIENCE;
        loop {
            // The console opens after the world is loaded
            match Self::log_in(address).await {
                Ok(console) => return Ok(console),
                Err(error) if Instant::now() > deadline => {
                    return Err(error.context(format!("Paper is not ready after {PAPER_PATIENCE:?}")));
                }
                Err(_) => sleep(Duration::from_millis(250)).await,
            }
        }
    }

    pub async fn remove() -> Result<()> {
        docker(&["rm", "-f", &paper_container()]).await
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

/// Sends a packet of the RCON protocol and reads the answer.
async fn exchange(console: &mut TcpStream, kind: i32, body: &str) -> Result<(i32, String)> {
    let mut packet = Vec::new();
    packet.extend(i32::try_from(body.len() + 10)?.to_le_bytes());
    packet.extend(1i32.to_le_bytes());
    packet.extend(kind.to_le_bytes());
    packet.extend(body.as_bytes());
    packet.extend([0, 0]);
    console.write_all(&packet).await?;
    let length = usize::try_from(console.read_i32_le().await?)?;
    ensure!((10..=8192).contains(&length), "the console sends an answer of {length} bytes");
    let mut answer = vec![0; length];
    console.read_exact(&mut answer).await?;
    let id = i32::from_le_bytes([answer[0], answer[1], answer[2], answer[3]]);
    Ok((id, String::from_utf8_lossy(&answer[8..length - 2]).into_owned()))
}

async fn docker(arguments: &[&str]) -> Result<()> {
    let output = Command::new("docker").args(arguments).output().await.context("docker can not be started")?;
    let command = arguments.join(" ");
    ensure!(output.status.success(), "docker {command}: {}", String::from_utf8_lossy(&output.stderr).trim());
    Ok(())
}

pub fn port_from(variable: &str, default: u16) -> Result<u16> {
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

/// What runs as the proxy
#[derive(Clone, Copy)]
pub enum Program<'a> {
    Binary(&'a Path),
    /// An image of Docker on this machine. The limits are written as for `docker run`. The one of the
    /// memory is hard: there is no swap, and the system ends the container if it needs more. Its health check
    /// runs as usual. It can only write to the directory.
    Image { name: &'a str, memory: &'a str, processors: &'a str },
}

/// The proxy under test, in a process of its own
pub struct Geyserite {
    pub address: SocketAddr,
    binary: PathBuf,
    config: PathBuf,
    process: Child,
    log: Arc<Mutex<Vec<String>>>,
    /// If it runs in one
    container: Option<String>,
}

impl Geyserite {
    /// The directory keeps what the proxy downloads for the next time.
    pub async fn start(binary: &Path, directory: &Path, java_port: u16) -> Result<Self> {
        Self::start_program(Program::Binary(binary), directory, java_port).await
    }

    /// Like [`Self::start`], with these environment variables
    pub async fn start_with(
        binary: &Path,
        directory: &Path,
        java_port: u16,
        variables: &[(&str, &str)],
    ) -> Result<Self> {
        Self::start_program_with(Program::Binary(binary), directory, java_port, variables).await
    }

    pub async fn start_program(program: Program<'_>, directory: &Path, java_port: u16) -> Result<Self> {
        Self::start_program_with(program, directory, java_port, own_limit(&program)).await
    }

    async fn start_program_with(
        program: Program<'_>,
        directory: &Path,
        java_port: u16,
        variables: &[(&str, &str)],
    ) -> Result<Self> {
        let config = format!(
            "remote:
  address: 127.0.0.1
  port: {java_port}
  auth-type: offline
advanced:
  bedrock:
    validate-bedrock-login: false
"
        );
        Self::run(program, directory, &config, variables).await
    }

    /// Starts it with a config that says everything but its own ports.
    pub async fn start_with_config(binary: &Path, directory: &Path, config: &str) -> Result<Self> {
        let program = Program::Binary(binary);
        Self::run(program, directory, config, own_limit(&program)).await
    }

    async fn run(
        program: Program<'_>,
        directory: &Path,
        settings: &str,
        variables: &[(&str, &str)],
    ) -> Result<Self> {
        let (port, webrtc_port) = (free_port()?, free_port()?);
        std::fs::create_dir_all(directory)?;
        let bedrock = format!(
            "bedrock:
  address: 0.0.0.0
  port: {port}
  transport: both
  webrtc-port: {webrtc_port}
  signaling:
    stun-discovery: false
"
        );
        let config = directory.join("config.yml");
        std::fs::write(&config, bedrock + settings)?;
        let environment = [
            ("RUST_LOG", std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_owned())),
            ("NO_COLOR", "1".to_owned()),
            // Nobody outside has to know about the tests
            ("GEYSER_STUN_SERVERS", String::new()),
            // All players come from the same address, and only three may do so within four seconds
            ("GEYSER_RAK_RATE_LIMITING_DISABLED", "true".to_owned()),
        ];
        let variables = variables.iter().map(|(name, value)| (*name, (*value).to_owned()));
        let environment: Vec<_> = environment.into_iter().chain(variables).collect();
        let mut container = None;
        let mut command = match program {
            Program::Binary(binary) => {
                let mut command = std::process::Command::new(binary);
                command.arg("--config").arg(&config).envs(environment);
                command
            }
            Program::Image { name, memory, processors } => {
                let container = container.insert(format!("geyserite-test-{port}"));
                let owner = std::fs::metadata(directory)?;
                let mut command = std::process::Command::new("docker");
                command.args(["run", "--name", container, "--network", "host", "--read-only"]);
                command.args(["--memory", memory, "--memory-swap", memory, "--cpus", processors]);
                command.arg("--user").arg(format!("{}:{}", owner.uid(), owner.gid()));
                command.arg("--volume").arg(format!("{}:/data", directory.canonicalize()?.display()));
                for (name, value) in environment {
                    command.arg("--env").arg(format!("{name}={value}"));
                }
                command.args([name, "--config", "/data/config.yml"]);
                command
            }
        };
        let mut process = command
            .current_dir(directory)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("{} can not be started", command.get_program().to_string_lossy()))?;
        let log = Arc::new(Mutex::new(Vec::new()));
        let output = tokio::process::ChildStdout::from_std(process.stdout.take().context("no output")?)?;
        let errors = tokio::process::ChildStderr::from_std(process.stderr.take().context("no errors")?)?;
        tokio::spawn(keep_lines(output, log.clone()));
        tokio::spawn(keep_lines(errors, log.clone()));
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let mut proxy =
            Self { address, binary: command.get_program().into(), config, process, log, container };

        let deadline = Instant::now() + PROXY_PATIENCE;
        while !proxy.log_since(0).iter().any(|line| line.contains("INFO] Done (")) {
            if let Some(status) = proxy.process.try_wait()? {
                let why = if proxy.ran_out_of_memory()? { ", as it needed more memory than it may have" } else { "" };
                bail!("the proxy stops with {status} at the start{why}:\n{}", proxy.log_since(0).join("\n"));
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

    /// Whether `--health` says that it takes players, as a container asks
    pub async fn is_healthy(&self) -> Result<bool> {
        let directory = self.config.parent().context("the config is in a directory")?;
        let mut check = Command::new(&self.binary);
        let output = check.arg("--health").arg("--config").arg(&self.config).current_dir(directory).output().await?;
        Ok(output.status.success())
    }

    /// The most memory that was in use at once, in MiB, where the system tells it
    pub fn peak_memory(&self) -> Result<f64> {
        let status = std::fs::read_to_string(format!("/proc/{}/status", self.process.id()))?;
        let peak = status.lines().find_map(|line| line.strip_prefix("VmHWM:")?.trim().strip_suffix(" kB"));
        Ok(peak.context("the system tells no peak")?.parse::<f64>()? / 1024.0)
    }

    /// The process on this machine, also of a container
    pub fn process_id(&self) -> Result<u32> {
        let Some(container) = &self.container else { return Ok(self.process.id()) };
        inspect(container, "{{.State.Pid}}")?.parse().context("docker does not know the process")
    }

    /// The size of the image in bytes, if it runs from one
    pub fn image_size(&self) -> Result<Option<u64>> {
        let Some(container) = &self.container else { return Ok(None) };
        let image = inspect(container, "{{.Image}}")?;
        Ok(Some(inspect(&image, "{{.Size}}")?.parse()?))
    }

    /// Whether the system ended the container because it needed too much memory
    pub fn ran_out_of_memory(&self) -> Result<bool> {
        self.container.as_ref().map_or(Ok(false), |container| Ok(inspect(container, "{{.State.OOMKilled}}")? == "true"))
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
                // Java says 130 after this signal, also when all went well
                ensure!(matches!(status.code(), Some(0 | 130)), "the proxy stops with {status}");
                return Ok(());
            }
            ensure!(Instant::now() < deadline, "the proxy still runs 15 s after it was told to stop");
            sleep(Duration::from_millis(50)).await;
        }
    }
}

impl Drop for Geyserite {
    fn drop(&mut self) {
        if let Some(container) = &self.container {
            let _ = std::process::Command::new("docker").args(["rm", "-f", container]).output();
        }
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Whatever else runs in the same container must not keep a binary from its memory, unless whoever starts the
/// tests sets a limit. An image has its own.
fn own_limit(program: &Program) -> &'static [(&'static str, &'static str)] {
    match program {
        Program::Binary(_) if std::env::var_os("GEYSER_MEMORY_LIMIT").is_none() => &[("GEYSER_MEMORY_LIMIT", "none")],
        _ => &[],
    }
}

fn inspect(container: &str, format: &str) -> Result<String> {
    let output = std::process::Command::new("docker").args(["inspect", "--format", format, container]).output()?;
    ensure!(output.status.success(), "docker does not know {container}");
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

async fn keep_lines(output: impl tokio::io::AsyncRead + Unpin, log: Arc<Mutex<Vec<String>>>) {
    let mut lines = BufReader::new(output).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        log.lock().unwrap_or_else(PoisonError::into_inner).push(line);
    }
}

/// A port nobody uses, for UDP and for TCP
pub fn free_port() -> Result<u16> {
    for _ in 0..100 {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        let port = socket.local_addr()?.port();
        if TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).is_ok() {
            return Ok(port);
        }
    }
    bail!("there is no free port")
}
