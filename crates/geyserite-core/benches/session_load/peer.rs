//! The second process: the Bedrock clients, and a Java server that reads whatever it gets

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bedrock_protocol_rs::packet::{PlayerAuthInputPacket, VersionedPacket};
use bedrock_protocol_rs::types::VarIntWrite;
use bytes::{BufMut, Bytes, BytesMut};
use geyserite_core::network::DEFAULT_BEDROCK_PROTOCOL;
use rak_rs::client::Client;
use rak_rs::protocol::reliability::Reliability;

const ARGUMENT: &str = "--peer-of-port";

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

async fn client(port: u16, playing: Arc<AtomicBool>) {
    let mut client = Client::new(11, 1400);
    client.connect(format!("127.0.0.1:{port}").as_str()).await.expect("the client connects");
    let mut interval = tokio::time::interval(Duration::from_millis(50));
    let mut tick = 0;
    loop {
        tokio::select! {
            packet = client.recv() => if packet.is_err() { return },
            _ = interval.tick() => if playing.load(Ordering::Relaxed) {
                tick += 1;
                let input = player_input(tick);
                client.send_immediate(&input, Reliability::ReliableOrd, 0).await.expect("the client is connected");
            },
        }
    }
}

fn player_input(tick: u64) -> Vec<u8> {
    let mut body = BytesMut::new();
    body.write_unsigned_var_int(PlayerAuthInputPacket::packet_id());
    body.extend_from_slice(&player_input_body(tick));
    let mut batch = BytesMut::new();
    batch.put_u8(0xFE);
    batch.write_unsigned_var_int(body.len() as u32);
    batch.extend_from_slice(&body);
    batch.to_vec()
}

/// The player runs in circles on the surface
pub fn player_input_body(tick: u64) -> Bytes {
    let angle = tick as f32 / 20.0;
    let packet = PlayerAuthInputPacket {
        position: (8.0 + angle.cos() * 4.0, 66.62, 8.0 + angle.sin() * 4.0),
        rotation: (0.0, angle, angle),
        tick,
        ..PlayerAuthInputPacket::new()
    };
    let mut body = BytesMut::new();
    packet.serialize(&mut body, DEFAULT_BEDROCK_PROTOCOL).expect("a valid packet");
    body.freeze()
}
