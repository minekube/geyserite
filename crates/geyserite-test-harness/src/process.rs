//! The processes the tests need: the proxy under test and the Paper server behind it

use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::time::{sleep, timeout, Instant};

/// Whether the tests play with the Java Geyser, see `e2e/network/java-geyser.sh`
pub fn is_original() -> bool {
    std::env::var_os("GEYSER_JAR").is_some()
}

/// The root of the repository
pub fn repository() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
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
    /// Its overworld has 2,032 blocks from bottom to top
    pub const TALL: Self = Self {
        service: "paper-tall",
        container: ("GEYSERITE_TALL_PAPER_NAME", "geyserite-tall-paper"),
        port: ("GEYSERITE_TALL_PAPER_PORT", 25584),
        console: ("GEYSERITE_TALL_RCON_PORT", 25585),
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
/// How long after they left the proxy may still know somebody
const LEAVING_PATIENCE: Duration = Duration::from_secs(10);
const ANSWER_PATIENCE: Duration = Duration::from_secs(10);
/// A flag of `CreateProcess`
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;

/// The Paper server of `e2e/docker-compose.yml` with its console
pub struct Paper {
    pub port: u16,
    console_address: SocketAddr,
    console: tokio::sync::Mutex<TcpStream>,
    /// Missing if somebody else started it
    container: Option<String>,
}

impl Paper {
    /// Starts the server with a new world, or uses the one that runs if it may.
    ///
    /// With `GEYSERITE_LIVE_PAPER_RUNS` somebody else has started it, such as `benchmarks/scenes.ts`, and removes it, too.
    pub async fn start(server: PaperServer, reuses: bool) -> Result<Self> {
        let port = port_from(server.port.0, server.port.1)?;
        let console = SocketAddr::from((Ipv4Addr::LOCALHOST, port_from(server.console.0, server.console.1)?));
        if std::env::var_os("GEYSERITE_LIVE_PAPER_RUNS").is_some() {
            return Ok(Self { container: Some(server.container()), ..Self::wait_for(port, console).await? });
        }
        if !reuses {
            Self::remove(server).await?;
        }
        let compose = repository().join("e2e/docker-compose.yml");
        docker(&[
            "compose",
            "-p",
            &server.container(),
            "-f",
            &compose.to_string_lossy(),
            "up",
            "-d",
            "--build",
            server.service,
        ])
        .await?;
        Ok(Self { container: Some(server.container()), ..Self::wait_for(port, console).await? })
    }

    /// Waits until a server runs that somebody else started.
    pub async fn wait_for(port: u16, console_address: SocketAddr) -> Result<Self> {
        let console = tokio::sync::Mutex::new(Self::open_console(console_address).await?);
        Ok(Self { port, console_address, console, container: None })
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

    pub async fn remove(server: PaperServer) -> Result<()> {
        docker(&["rm", "-f", &server.container()]).await
    }

    fn container(&self) -> Result<&str> {
        self.container.as_deref().context("nobody knows the container of the server")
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
        let container = self.container()?;
        let script = r#"mkdir -p "$(dirname "$1")" && cat > "$1""#;
        let mut docker = Command::new("docker")
            .args(["exec", "-i", "-u", "1000", container, "sh", "-c", script, "sh", file])
            .stdin(Stdio::piped())
            .spawn()
            .context("docker can not be started")?;
        docker.stdin.take().context("no input")?.write_all(content.as_bytes()).await?;
        ensure!(docker.wait().await?.success(), "{file} can not be written in {container}");
        Ok(())
    }

    /// Copies the key with which Floodgate on the server knows its proxy.
    pub async fn copy_floodgate_key(&self, to: &Path) -> Result<()> {
        let from = format!("{}:/data/plugins/floodgate/key.pem", self.container()?);
        docker(&["cp", &from, &to.to_string_lossy()]).await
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

    /// Data of commands that the server didn't understand and left out in the last seconds, although it says
    /// that the command worked
    pub async fn ignored_data(&self, seconds: u64) -> Result<Vec<String>> {
        let container = self.container()?;
        let since = format!("{seconds}s");
        let output = Command::new("docker").args(["logs", "--since", &since, container]).output().await?;
        let log = String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned();
        let mut ignored: Vec<_> =
            log.lines().filter_map(|line| Some(line[line.find("Failed to decode value")?..].to_owned())).collect();
        ignored.sort_unstable();
        ignored.dedup();
        Ok(ignored)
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

pub fn port_from(variable: &str, default: u16) -> Result<u16> {
    match std::env::var(variable) {
        Ok(port) => port.parse().with_context(|| format!("{variable} is not a port")),
        Err(_) => Ok(default),
    }
}

/// The proxy of this checkout, built like the tests, or the one of `GEYSERITE_BIN`
pub fn proxy_binary() -> Result<PathBuf> {
    build_proxy(&[])
}

/// The same, but it ends itself if threads wait for each other for ever, and says where. That makes every lock
/// slower, so a release build of the tests gets the usual one.
pub fn proxy_binary_with_deadlock_detection() -> Result<PathBuf> {
    build_proxy(if cfg!(debug_assertions) { &["--features", "deadlock-detection"] } else { &[] })
}

fn build_proxy(features: &[&str]) -> Result<PathBuf> {
    if let Some(binary) = std::env::var_os("GEYSERITE_BIN") {
        return Ok(binary.into());
    }
    let mut build = std::process::Command::new(env!("CARGO"));
    build.args(["build", "-p", "geyserite-standalone"]).args(features);
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    build.current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    ensure!(build.status()?.success(), "the proxy can not be built");
    // The tests are somewhere below <target>/<profile>, how deep depends on the version of cargo
    let tests = std::env::current_exe()?;
    let binary = tests
        .ancestors()
        .map(|directory| directory.join(format!("geyserite{}", std::env::consts::EXE_SUFFIX)))
        .find(|binary| binary.is_file());
    binary.context("the tests are not in a target directory")
}

/// What runs as the proxy
#[derive(Clone, Copy)]
pub enum Program<'a> {
    Binary(&'a Path),
    /// An image of Docker on this machine. The limits are written as for `docker run`. The one of the
    /// memory is hard: there is no swap, and the system ends the container if it needs more. Its health check
    /// runs as usual. It can only write to the directory.
    Image {
        name: &'a str,
        memory: &'a str,
        processors: &'a str,
    },
}

/// The proxy under test, in a process of its own
pub struct Geyserite {
    pub address: SocketAddr,
    pub binary: PathBuf,
    config: PathBuf,
    process: Child,
    console: ChildStdin,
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

    /// Starts it with a config that says everything but its own ports, and with these environment variables.
    pub async fn start_with_config(
        binary: &Path,
        directory: &Path,
        config: &str,
        variables: &[(&str, &str)],
    ) -> Result<Self> {
        let program = Program::Binary(binary);
        Self::run(program, directory, config, &[own_limit(&program), variables].concat()).await
    }

    async fn run(program: Program<'_>, directory: &Path, settings: &str, variables: &[(&str, &str)]) -> Result<Self> {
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
                // So that it can be stopped alone
                #[cfg(windows)]
                std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NEW_PROCESS_GROUP);
                command
            }
            Program::Image { name, memory, processors } => {
                let container = container.insert(format!("geyserite-test-{port}"));
                let mut command = std::process::Command::new("docker");
                command.args(["run", "--name", container, "--network", "host", "--read-only"]);
                command.args(["--memory", memory, "--memory-swap", memory, "--cpus", processors]);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    let owner = std::fs::metadata(directory)?;
                    command.arg("--user").arg(format!("{}:{}", owner.uid(), owner.gid()));
                }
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
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("{} can not be started", command.get_program().to_string_lossy()))?;
        let console = process.stdin.take().context("no console")?;
        let log = Arc::new(Mutex::new(Vec::new()));
        let output = tokio::process::ChildStdout::from_std(process.stdout.take().context("no output")?)?;
        let errors = tokio::process::ChildStderr::from_std(process.stderr.take().context("no errors")?)?;
        tokio::spawn(keep_lines(output, log.clone()));
        tokio::spawn(keep_lines(errors, log.clone()));
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let mut proxy =
            Self { address, binary: command.get_program().into(), config, process, console, log, container };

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
        std::fs::write(file, self.log_since(0).join("\n"))
            .with_context(|| format!("{} can not be written", file.display()))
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

    /// Fails if the proxy ended, and says why if its threads waited for each other for ever
    pub fn ensure_running(&mut self) -> Result<()> {
        let Some(status) = self.process.try_wait()? else { return Ok(()) };
        bail!("the proxy does not run anymore, it ended with {status}\n{}", self.deadlocks().unwrap_or_default());
    }

    /// What its threads did when they waited for each other for ever, if the proxy ended because of that
    pub fn deadlocks(&self) -> Option<String> {
        let log = self.log_since(0);
        let start = log.iter().position(|line| line.starts_with("DEADLOCK of "))?;
        Some(log[start..].join("\n"))
    }

    /// Waits until the proxy knows only so many players anymore, also of those who weren't in the game yet. Whoever
    /// it keeps can't join again, and nobody else would notice.
    pub async fn only_has(&mut self, players: usize) -> Result<()> {
        let deadline = Instant::now() + LEAVING_PATIENCE;
        loop {
            let (online, answer) = self.players().await?;
            if online == players {
                return Ok(());
            }
            ensure!(
                Instant::now() < deadline,
                "the proxy has {online} players instead of {players}, {LEAVING_PATIENCE:?} after the others left: {answer}"
            );
            sleep(Duration::from_millis(500)).await;
        }
    }

    /// How many players the proxy itself knows, and what its console says about it
    async fn players(&mut self) -> Result<(usize, String)> {
        let asked = self.log_length();
        writeln!(self.console, "geyser list").context("the proxy reads no commands")?;
        let deadline = Instant::now() + ANSWER_PATIENCE;
        loop {
            for line in self.log_since(asked) {
                let Some((_, count)) = line.split_once("Online Players (") else { continue };
                // The names come after it
                let count = count.split(')').next().unwrap_or_default();
                return Ok((count.parse().with_context(|| format!("not a number of players: {line}"))?, line));
            }
            ensure!(Instant::now() < deadline, "the proxy doesn't say within {ANSWER_PATIENCE:?} who is online");
            sleep(Duration::from_millis(20)).await;
        }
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
        peak_memory(self.process.id())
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

    /// Files and sockets that are open
    pub fn open_files(&self) -> Result<usize> {
        #[cfg(windows)]
        return Ok(geyserite_windows::process::look_at(self.process.id())?.1 as usize);
        #[cfg(unix)]
        open_files(self.process.id())
    }

    /// The memory in use, in MiB
    #[cfg_attr(windows, expect(clippy::unused_async, reason = "other systems have to ask a program"))]
    pub async fn memory(&self) -> Result<f64> {
        #[cfg(windows)]
        return Ok(geyserite_windows::process::look_at(self.process.id())?.0.resident as f64 / (1024.0 * 1024.0));
        #[cfg(unix)]
        memory(self.process.id()).await
    }

    /// Stops the proxy as Ctrl+C does and waits until it is gone.
    pub async fn stop(&mut self) -> Result<()> {
        #[cfg(unix)]
        Command::new("kill").args(["-INT", &self.process.id().to_string()]).status().await?;
        #[cfg(windows)]
        geyserite_windows::console::interrupt(self.process.id())?;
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

/// A build of the Java Geyser
struct JavaBuild {
    url: &'static str,
    sha256: &'static str,
    config_version: i32,
    /// The protocol of the newest Bedrock version that can be compared
    bedrock: i32,
    /// What it needs in the `bedrock` section for clients that come over RakNet
    transport: &'static str,
}

impl JavaBuild {
    /// The one that speaks to the same Java servers as this checkout
    fn of_this_version() -> Result<Self> {
        match geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION {
            "26.4.1" => Ok(Self {
                url:
                    "https://download.geysermc.org/v2/projects/geyser/versions/2.13.0/builds/1354/downloads/standalone",
                sha256: "4bf5b58ff1b56508c1df0059f2954d31611305d7f7ca622cbb28bc578206c2be",
                config_version: 12,
                // It believes that no item exists in 26.70 and 26.71, and gives all of them a name: see
                // `JavaItemRemapper.identity`
                bedrock: 2225,
                // Nobody outside has to know about the tests
                transport: "  transport: both\n  signaling:\n    stun-discovery: false\n",
            }),
            other => bail!("there is no Java Geyser known for Minecraft {other}"),
        }
    }

    fn is(&self, jar: &Path) -> bool {
        use sha2::{Digest, Sha256};
        let hash = |jar| Sha256::digest(jar).iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        std::fs::read(jar).is_ok_and(|jar| hash(jar) == self.sha256)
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
    /// The protocol of the newest Bedrock version that can be compared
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
            "run",
            "-d",
            "--name",
            &java_geyser_container(),
            "--cpus",
            "2",
            "--memory",
            "1500m",
            "-v",
            &volume,
            "-w",
            "/geyser",
            "-p",
            &published,
            "--add-host",
            "host.docker.internal:host-gateway",
            // The image of the Paper server, so there is nothing else to download
            "--entrypoint",
            "java",
            "itzg/minecraft-server:java25",
            "-Xmx1g",
            // As for our proxy, all players come from the same address
            "-DGeyser.RakRateLimitingDisabled=true",
            "-jar",
            "geyser.jar",
            "--nogui",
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
        // macOS gives the port for all addresses to one program while another one has it for the loopback address, and
        // that one gets the connections. So each has to be free
        let is_free = |address| TcpListener::bind((address, port)).is_ok();
        if is_free(Ipv4Addr::UNSPECIFIED) && is_free(Ipv4Addr::LOCALHOST) {
            return Ok(port);
        }
    }
    bail!("there is no free port")
}

#[cfg(unix)]
fn open_files(process: u32) -> Result<usize> {
    if cfg!(target_os = "linux") {
        return Ok(std::fs::read_dir(format!("/proc/{process}/fd"))?.count());
    }
    // A line that starts with an f for each of them, without the program and its libraries
    let output = std::process::Command::new("lsof")
        .args(["-nP", "-a", "-p", &process.to_string(), "-d", "0-1048576", "-Ff"])
        .output()?;
    let files = String::from_utf8_lossy(&output.stdout).lines().filter(|line| line.starts_with('f')).count();
    ensure!(files > 0, "lsof does not know the proxy");
    Ok(files)
}

#[cfg(unix)]
async fn memory(process: u32) -> Result<f64> {
    let output = Command::new("ps").args(["-o", "rss=", "-p", &process.to_string()]).output().await?;
    let kibibytes: f64 = String::from_utf8(output.stdout)?.trim().parse().context("ps does not know the proxy")?;
    Ok(kibibytes / 1024.0)
}

#[cfg(windows)]
fn peak_memory(process: u32) -> Result<f64> {
    Ok(geyserite_windows::process::look_at(process)?.0.peak as f64 / (1024.0 * 1024.0))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn peak_memory(process: u32) -> Result<f64> {
    let status = std::fs::read_to_string(format!("/proc/{process}/status"))?;
    let peak = status.lines().find_map(|line| line.strip_prefix("VmHWM:")?.trim().strip_suffix(" kB"));
    Ok(peak.context("the system tells no peak")?.parse::<f64>()? / 1024.0)
}

/// What macOS counts as the memory of a process
#[cfg(target_os = "macos")]
fn peak_memory(process: u32) -> Result<f64> {
    // SAFETY: a struct of numbers, of the size that belongs to this version
    let mut usage: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
    // SAFETY: it lives until the call is over
    let result = unsafe { libc::proc_pid_rusage(process as i32, libc::RUSAGE_INFO_V4, (&raw mut usage).cast()) };
    ensure!(result == 0, "the system tells no peak");
    Ok(usage.ri_lifetime_max_phys_footprint as f64 / (1024.0 * 1024.0))
}
