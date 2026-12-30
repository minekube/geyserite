//! A Java server in a process of its own

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use geyserite_test_harness::process::free_port;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::time::{sleep, timeout, Instant};

use crate::link_all;

const START_PATIENCE: Duration = Duration::from_secs(120);
const PATIENCE: Duration = Duration::from_secs(20);
const SECRET: &str = "secret";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Software {
    Paper,
    Folia,
    Velocity,
    Fabric,
}

pub struct Setup {
    pub name: &'static str,
    pub software: Software,
    pub floodgate: bool,
}

impl Setup {
    /// One of them had the plugin of Geyser before
    pub fn has_config_of_geyser(&self) -> bool {
        self.software == Software::Paper && !self.floodgate
    }
}

/// What has to be there before
pub struct Files {
    /// From `e2e/plugins/servers.sh`
    servers: PathBuf,
    /// The three jars
    plugins: PathBuf,
    /// The program that belongs to them, with the name it has in a release
    program: PathBuf,
}

impl Files {
    pub fn from_environment() -> Result<Self> {
        let path = |variable: &str| -> Result<PathBuf> {
            let path =
                std::env::var_os(variable).with_context(|| format!("{variable} is not set, see e2e/README.md"))?;
            std::fs::canonicalize(&path).with_context(|| format!("{variable} is {}", path.display()))
        };
        Ok(Self {
            servers: path("GEYSERITE_PLUGINS_SERVERS")?,
            plugins: path("GEYSERITE_PLUGINS_JARS")?,
            program: path("GEYSERITE_PLUGINS_PROGRAM")?,
        })
    }
}

pub struct JavaServer {
    pub port: u16,
    process: Child,
    console: tokio::sync::Mutex<ChildStdin>,
    log: Arc<Mutex<Vec<String>>>,
}

impl JavaServer {
    /// Starts one with the plugin. It has nothing but what somebody would have who only put the jars there, apart
    /// from the ports.
    pub async fn start(
        setup: &Setup,
        files: &Files,
        directory: &Path,
        bedrock: u16,
        backend: Option<u16>,
    ) -> Result<Self> {
        let (server, jars, data, plugin, others): (_, _, _, _, &[&str]) = match setup.software {
            Software::Paper => ("paper", "plugins", "plugins/Geyserite", "geyserite-paper.jar", &[]),
            // There is none for the newest version of the game yet
            Software::Folia => ("folia", "plugins", "plugins/Geyserite", "geyserite-paper.jar", &["viaversion.jar"]),
            Software::Velocity => ("velocity", "plugins", "plugins/geyserite", "geyserite-velocity.jar", &[]),
            Software::Fabric => ("fabric", "mods", "config/geyserite", "geyserite-fabric.jar", &["fabric-api.jar"]),
        };
        let bin = directory.join(data).join("bin");
        std::fs::create_dir_all(&bin)?;
        std::fs::create_dir_all(directory.join(jars))?;
        // As somebody does whose server can't download it
        std::fs::copy(&files.program, bin.join(files.program.file_name().context("a file")?))?;
        std::fs::copy(files.plugins.join(plugin), directory.join(jars).join(plugin))?;
        for jar in others {
            std::fs::copy(files.servers.join(jar), directory.join(jars).join(jar))?;
        }
        if setup.floodgate {
            let jar = match setup.software {
                Software::Paper | Software::Folia => "floodgate-spigot.jar",
                Software::Velocity => "floodgate-velocity.jar",
                Software::Fabric => "floodgate-fabric.jar",
            };
            std::fs::copy(files.servers.join(jar), directory.join(jars).join(jar))?;
        }

        let webrtc = free_port()?;
        let port = free_port()?;
        let mut variables = vec![
            // The clients have no Microsoft account, and nobody outside has to know about the tests
            ("GEYSER_ADVANCED_BEDROCK_VALIDATE_BEDROCK_LOGIN", "false".to_owned()),
            ("GEYSER_STUN_SERVERS", String::new()),
        ];
        if setup.has_config_of_geyser() {
            let geyser = directory.join("plugins/Geyser-Spigot");
            std::fs::create_dir_all(&geyser)?;
            let config = format!("bedrock:\n  port: {bedrock}\n  transport: both\n  webrtc-port: {webrtc}\nremote:\n  auth-type: offline\n");
            std::fs::write(geyser.join("config.yml"), config)?;
        } else {
            variables.extend([
                ("GEYSER_BEDROCK_PORT", bedrock.to_string()),
                ("GEYSER_BEDROCK_TRANSPORT", "both".to_owned()),
                ("GEYSER_BEDROCK_WEBRTC_PORT", webrtc.to_string()),
            ]);
            if !setup.floodgate {
                variables.push(("GEYSER_JAVA_AUTH_TYPE", "offline".to_owned()));
            }
        }
        if let Some(backend) = backend {
            let online = setup.floodgate;
            let config = format!(
                "config-version = \"2.9\"
bind = \"0.0.0.0:{port}\"
online-mode = {online}
player-info-forwarding-mode = \"modern\"
forwarding-secret-file = \"forwarding.secret\"

[servers]
one = \"127.0.0.1:{backend}\"
try = [\"one\"]

[forced-hosts]

[advanced]
# They join faster than anybody would
login-ratelimit = 0
"
            );
            std::fs::write(directory.join("velocity.toml"), config)?;
            std::fs::write(directory.join("forwarding.secret"), SECRET)?;
        } else {
            // Floodgate lets Bedrock players join a server for Java accounts
            game_settings(directory, port, setup.floodgate)?;
        }
        Self::run_jar(files, server, directory, port, variables).await
    }

    /// A Paper that players only reach through Velocity
    pub async fn start_backend(files: &Files, directory: &Path) -> Result<Self> {
        let port = free_port()?;
        std::fs::create_dir_all(directory.join("config"))?;
        game_settings(directory, port, false)?;
        let config =
            format!("proxies:\n  velocity:\n    enabled: true\n    online-mode: false\n    secret: {SECRET}\n");
        std::fs::write(directory.join("config/paper-global.yml"), config)?;
        let server = Self::run_jar(files, "paper", directory, port, Vec::new()).await?;
        server.until(0, "Done (").await?;
        Ok(server)
    }

    async fn run_jar(
        files: &Files,
        name: &str,
        directory: &Path,
        port: u16,
        variables: Vec<(&str, String)>,
    ) -> Result<Self> {
        let unpacked = files.servers.join(name);
        if unpacked.is_dir() {
            link_all(&unpacked, directory)?;
        }
        // Java only knows these names then, so nobody outside hears of the tests
        std::fs::write(directory.join("hosts"), "127.0.0.1 localhost\n")?;
        let java = std::env::var_os("JAVA_HOME").map_or("java".into(), |home| PathBuf::from(home).join("bin/java"));
        let mut command = Command::new(java);
        command
            .args(["-Xmx1g", "-Djdk.net.hosts.file=hosts", "-jar"])
            .arg(files.servers.join(format!("{name}.jar")))
            .args(if name == "velocity" { &[][..] } else { &["nogui"] })
            .envs(variables)
            .current_dir(directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true);
        let output = std::fs::File::create(directory.join("errors.log"))?;
        let mut process = command.stderr(output).spawn().context("java can not be started")?;
        let console = tokio::sync::Mutex::new(process.stdin.take().context("no console")?);
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut lines = BufReader::new(process.stdout.take().context("no output")?).split(b'\n');
        let mut file = tokio::fs::File::create(directory.join("output.log")).await?;
        let kept = log.clone();
        tokio::spawn(async move {
            while let Ok(Some(line)) = lines.next_segment().await {
                let line = String::from_utf8_lossy(&line).trim_end().to_owned();
                let _ = file.write_all(format!("{line}\n").as_bytes()).await;
                kept.lock().unwrap_or_else(PoisonError::into_inner).push(line);
            }
            let _ = file.flush().await;
        });
        Ok(Self { port, process, console, log })
    }

    /// The lines of the log after the first ones
    pub fn log(&self, line: usize) -> Vec<String> {
        self.log.lock().unwrap_or_else(PoisonError::into_inner).get(line..).unwrap_or_default().to_vec()
    }

    /// Waits for a line after the first ones.
    pub async fn until(&self, seen: usize, part: &str) -> Result<String> {
        let patience = if seen == 0 { START_PATIENCE } else { PATIENCE };
        let deadline = Instant::now() + patience;
        loop {
            let log = self.log(seen);
            if let Some(line) = log.iter().find(|line| line.contains(part)) {
                return Ok(line.clone());
            }
            if Instant::now() > deadline {
                bail!(
                    "the server doesn't say \"{part}\" within {patience:?}, but:\n{}",
                    log[log.len().saturating_sub(15)..].join("\n")
                );
            }
            sleep(Duration::from_millis(20)).await;
        }
    }

    /// Types a command into the console.
    pub async fn run(&self, command: &str) -> Result<()> {
        let mut console = self.console.lock().await;
        console.write_all(format!("{command}\n").as_bytes()).await?;
        console.flush().await.context("the server reads no commands")
    }

    pub async fn stop(&mut self) -> Result<()> {
        self.run(if self.is_velocity() { "shutdown" } else { "stop" }).await?;
        let status = timeout(PATIENCE, self.process.wait()).await.context("the server does not stop")??;
        ensure!(status.success(), "the server ends with {status}");
        Ok(())
    }

    fn is_velocity(&self) -> bool {
        self.log(0).iter().any(|line| line.contains("Booting up Velocity"))
    }

    /// Ends it like the kernel does without memory.
    pub async fn kill(&mut self) -> Result<()> {
        self.process.kill().await.context("the server can not be killed")
    }
}

fn game_settings(directory: &Path, port: u16, online: bool) -> Result<()> {
    std::fs::write(directory.join("eula.txt"), "eula=true\n")?;
    // They join again faster than Paper lets anybody
    std::fs::write(directory.join("bukkit.yml"), "settings:\n  connection-throttle: -1\n")?;
    let settings = format!(
        "server-port={port}\nonline-mode={online}\nlevel-type=minecraft\\:flat\nview-distance=3\n\
         simulation-distance=3\nspawn-protection=0\ngenerate-structures=false\nenforce-secure-profile=false\nwhite-list=false\n"
    );
    Ok(std::fs::write(directory.join("server.properties"), settings)?)
}
