//! The second process: the Bedrock clients, and a Java server that reads whatever it gets

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bedrock_protocol_rs::network::Connection;
use bedrock_protocol_rs::packet::{PlayerAuthInputPacket, VersionedPacket};
use bytes::{Bytes, BytesMut};
use geyserite_core::network::DEFAULT_BEDROCK_PROTOCOL;

const ARGUMENT: &str = "--peer-of-port";

/// Compresses and encrypts from now on, as after the login. Both sides know the key.
pub async fn secure(connection: &Connection) {
    connection.set_protocol_version(DEFAULT_BEDROCK_PROTOCOL);
    connection.enable_compression(1, 6).await;
    connection.enable_encryption([7; 32]).await.expect("the connection is open");
}

pub struct Peers {
    input: Mutex<ChildStdin>,
    java_address: SocketAddr,
    process: Child,
}

impl Peers {
    pub fn start(port: u16) -> Self {
        let mut process = Command::new(std::env::current_exe().expect("this program"))
            .args([ARGUMENT, &port.to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the second process");
        let mut line = String::new();
        BufReader::new(process.stdout.take().expect("its output")).read_line(&mut line).expect("its address");
        Self {
            input: Mutex::new(process.stdin.take().expect("its input")),
            java_address: line.trim().parse().expect("an address"),
            process,
        }
    }

    pub fn java_address(&self) -> SocketAddr {
        self.java_address
    }

    pub fn connect(&self) {
        self.send("connect");
    }

    /// Makes the clients walk around
    pub fn play(&self) {
        self.send("play");
    }

    fn send(&self, command: &str) {
        writeln!(self.input.lock().unwrap(), "{command}").expect("the second process runs");
    }
}

impl Drop for Peers {
    fn drop(&mut self) {
        let _ = self.process.kill();
    }
}

pub fn server_port_from_args() -> Option<u16> {
    let args: Vec<String> = std::env::args().collect();
    let index = args.iter().position(|arg| arg == ARGUMENT)?;
    Some(args[index + 1].parse().expect("a port"))
}

pub fn run(port: u16) {
    use_all_processors();
    let java = TcpListener::bind("127.0.0.1:0").expect("a port");
    println!("{}", java.local_addr().expect("an address"));
    std::thread::spawn(move || {
        for mut stream in java.incoming().flatten() {
            std::thread::spawn(move || {
                let mut buffer = [0; 16 * 1024];
                while stream.read(&mut buffer).is_ok_and(|read| read > 0) {}
            });
        }
    });

    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    let playing = Arc::new(AtomicBool::new(false));
    // Ends with the other process
    for command in std::io::stdin().lines().map_while(Result::ok) {
        match command.as_str() {
            "connect" => {
                runtime.spawn(client(port, playing.clone()));
            }
            "play" => playing.store(true, Ordering::Relaxed),
            other => panic!("unknown command {other}"),
        }
    }
    std::process::exit(0);
}

/// The first process can be limited to one of them, which the clients would then need as well
fn use_all_processors() {
    #[cfg(target_os = "linux")]
    // SAFETY: a zeroed set of processors is valid, and the system only reads it. If the system
    // refuses, everything stays as it was.
    unsafe {
        let mut processors: libc::cpu_set_t = std::mem::zeroed();
        (0..libc::CPU_SETSIZE as usize).for_each(|processor| libc::CPU_SET(processor, &mut processors));
        libc::sched_setaffinity(0, size_of::<libc::cpu_set_t>(), &processors);
    }
}

async fn client(port: u16, playing: Arc<AtomicBool>) {
    let server = SocketAddr::from(([127, 0, 0, 1], port));
    let connection = Arc::new(Connection::connect_raknet(server).await.expect("the client connects"));
    secure(&connection).await;
    let receiver = connection.clone();
    tokio::spawn(async move { while receiver.recv_raw().await.is_ok() {} });
    let mut interval = tokio::time::interval(Duration::from_millis(50));
    for tick in 0.. {
        interval.tick().await;
        if playing.load(Ordering::Relaxed) && connection.send(&player_input(tick)).await.is_err() {
            return;
        }
    }
}

/// The player runs in circles on the surface
fn player_input(tick: u64) -> PlayerAuthInputPacket {
    let angle = tick as f32 / 20.0;
    PlayerAuthInputPacket {
        position: (8.0 + angle.cos() * 4.0, 66.62, 8.0 + angle.sin() * 4.0),
        rotation: (0.0, angle, angle),
        tick,
        ..PlayerAuthInputPacket::new()
    }
}

pub fn player_input_body(tick: u64) -> Bytes {
    let mut body = BytesMut::new();
    player_input(tick).serialize(&mut body, DEFAULT_BEDROCK_PROTOCOL).expect("a valid packet");
    body.freeze()
}
