//! A host program that starts and stops Geyserite with the arguments of a native image of Geyser, and is the
//! proxy between it and the Java server: it takes the PROXY protocol header off and terminates Floodgate.

#![expect(clippy::disallowed_methods, clippy::unwrap_used, reason = "it is a test")]

#![cfg(unix)]

#[path = "../../geyserite-test-harness/tests/hostile/server.rs"]
mod server;

use std::net::{SocketAddr, UdpSocket};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use bytes::Buf;
use geyserite_core::util::floodgate::FloodgateCipher;
use geyserite_protocol_java::packet::{read_string_max, read_varint};
use geyserite_test_harness::client::{Client, Keeps, Options, Player, Transport, NEWEST};
use tokio::io::{copy_bidirectional, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::{TcpListener, TcpStream};
use tokio::process::{Child, ChildStdout, Command};
use tokio::sync::mpsc;
use tokio::time::timeout;

use server::Server;

const CONFIG: &str = include_str!("../../geyserite-core/src/config/testdata/embedded.yml");
const KEY: [u8; 16] = [0x24; 16];
const PATIENCE: Duration = Duration::from_secs(60);
/// How long the host waits after SIGTERM before it kills the program
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(30);
/// The host stops reading for good at a longer line, and then the program can no longer write.
const LONGEST_LINE: usize = 1024 * 1024;

const ARGUMENTS: [&str; 16] = [
    "--nogui",
    "-DgeyserSignalingAddress=0.0.0.0",
    "-Xmx512m",
    "-XX:MaxHeapFree=4m",
    "-XX:+CollectYoungGenerationSeparately",
    "-XX:ActiveProcessorCount=1",
    "-Dio.netty.maxDirectMemory=67108864",
    "-XX:MaxDirectMemorySize=64m",
    "-Dio.netty.allocator.type=unpooled",
    "-Dio.netty.allocator.numHeapArenas=1",
    "-Dio.netty.allocator.numDirectArenas=1",
    "-Dio.netty.eventLoopThreads=2",
    "-Dio.netty.recycler.maxCapacityPerThread=0",
    "-Dio.netty.leakDetection.level=disabled",
    "-Djava.util.concurrent.ForkJoinPool.common.parallelism=1",
    "-Dlog4j2.disableJmx=true",
];

/// The program in a folder, with only a few variables.
fn program(folder: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_geyserite"));
    command
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command.env_clear().env("PATH", "/usr/bin:/bin").env("HOME", folder);
    command
}

/// Starts it as the host does: in a process group of its own, with the other end of a socket as file 3.
fn start(folder: &Path) -> (Child, UnixStream) {
    let (host, ingress) = UnixStream::pair().unwrap();
    let mut command = program(folder);
    command.args(ARGUMENTS).process_group(0);
    let file = ingress.as_raw_fd();
    // SAFETY: both calls are allowed between fork and exec
    unsafe {
        command.pre_exec(move || {
            let copied = if file == 3 { libc::fcntl(3, libc::F_SETFD, 0) } else { libc::dup2(file, 3) };
            if copied < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    (command.spawn().unwrap(), host)
}

/// Free for TCP and for UDP
fn free_port() -> u16 {
    loop {
        let port = UdpSocket::bind("0.0.0.0:0").unwrap().local_addr().unwrap().port();
        if std::net::TcpListener::bind(("0.0.0.0", port)).is_ok() {
            return port;
        }
    }
}

/// The folder that the host makes, with addresses of this machine. Clients of a test have no account.
fn folder(bedrock: u16, webrtc: u16, java: u16) -> tempfile::TempDir {
    let mut config = CONFIG.to_owned();
    for (from, to) in [
        ("udp.example", "127.0.0.1".to_owned()),
        ("203.0.113.7:19133", format!("127.0.0.1:{webrtc}")),
        ("    port: 19132", format!("    port: {bedrock}")),
        ("webrtc-port: 19133", format!("webrtc-port: {webrtc}")),
        ("port: 25567", format!("port: {java}")),
        ("advanced:\n", "advanced:\n    bedrock:\n        validate-bedrock-login: false\n".to_owned()),
    ] {
        assert_eq!(config.matches(from).count(), 1, "{from}");
        config = config.replace(from, &to);
    }
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("config.yml"), config).unwrap();
    std::fs::write(folder.path().join("key.bin"), KEY).unwrap();
    std::fs::write(folder.path().join("permissions.yml"), "default-permissions: []\n").unwrap();
    folder
}

async fn next_line(lines: &mut Lines<BufReader<ChildStdout>>) -> String {
    let line = timeout(PATIENCE, lines.next_line()).await.expect("the program says something").unwrap();
    line.expect("the program still runs")
}

/// Everything up to the line that the host takes for a finished start
async fn until_ready(program: &mut Child) -> (Vec<String>, Lines<BufReader<ChildStdout>>) {
    let mut lines = BufReader::new(program.stdout.take().unwrap()).lines();
    let mut seen = Vec::new();
    while !seen.last().is_some_and(|line: &String| line.contains("Done (")) {
        seen.push(next_line(&mut lines).await);
    }
    (seen, lines)
}

async fn signaling_status(address: SocketAddr) -> String {
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream.write_all(b"GET /v1/join HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").await.unwrap();
    let mut answer = String::new();
    timeout(PATIENCE, stream.read_to_string(&mut answer)).await.unwrap().unwrap();
    answer
}

/// What the proxy gets to know about a player before it lets them through.
struct Arrival {
    address: SocketAddr,
    host: String,
    identity: String,
}

/// Is the proxy in front of the Java server: takes the PROXY protocol header off, reads who
/// the player is, and passes everything else on.
async fn run_proxy(listener: TcpListener, backend: SocketAddr, arrivals: mpsc::UnboundedSender<Arrival>) {
    while let Ok((mut player, _)) = listener.accept().await {
        let arrivals = arrivals.clone();
        tokio::spawn(async move {
            let (arrival, received) = read_handshake(&mut player).await;
            arrivals.send(arrival).unwrap();
            let mut server = TcpStream::connect(backend).await.unwrap();
            server.write_all(&received).await.unwrap();
            // Ends with an error if one side is cut off
            let _ = copy_bidirectional(&mut player, &mut server).await;
        });
    }
}

/// The arrival, and what came behind the header
async fn read_handshake(stream: &mut TcpStream) -> (Arrival, Vec<u8>) {
    let mut received = Vec::new();
    loop {
        assert_ne!(
            timeout(PATIENCE, stream.read_buf(&mut received)).await.unwrap().unwrap(),
            0,
            "{received:?}"
        );
        // Version 2 for TCP over IPv4, and a packet behind it
        let Some((header, packets)) = received.split_at_checked(28) else { continue };
        assert_eq!(&header[..16], b"\r\n\r\n\0\r\nQUIT\n\x21\x11\0\x0c");
        let source: [u8; 4] = header[16..20].try_into().unwrap();
        let address = SocketAddr::from((source, u16::from_be_bytes([header[24], header[25]])));
        let mut packet = packets;
        let Ok(length) = read_varint(&mut packet) else { continue };
        if packet.remaining() < length as usize {
            continue;
        }
        assert_eq!(read_varint(&mut packet).unwrap(), 0, "the handshake comes first");
        read_varint(&mut packet).unwrap();
        let host = read_string_max(&mut packet, 1024).unwrap();
        let (host, identity) = host.split_once('\0').expect("a host name and the identity");
        let identity = FloodgateCipher::new(&KEY).unwrap().decrypt(identity).unwrap();
        let identity = String::from_utf8(identity).unwrap();
        return (Arrival { address, host: host.to_owned(), identity }, packets.to_vec());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn players_join_through_a_geyserite_that_another_program_starts() {
    let server = Server::start().await.unwrap();
    let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (bedrock, webrtc) = (free_port(), free_port());
    let folder = folder(bedrock, webrtc, proxy.local_addr().unwrap().port());
    let (sender, mut arrivals) = mpsc::unbounded_channel();
    tokio::spawn(run_proxy(proxy, server.address, sender));

    let (mut geyserite, ingress) = start(folder.path());
    let (mut log, mut lines) = until_ready(&mut geyserite).await;
    let said = |text: &str| log.iter().any(|line| line.contains(text));
    assert!(said("Ignored options for the JVM: -Xmx512m -XX:MaxHeapFree=4m"), "{log:#?}");
    // Scripts wait for this line of Geyser
    assert!(said(&format!("Started Geyser on 127.0.0.1:{bedrock}")), "{log:#?}");
    // Signaling has the other address, and the UDP ports stay where they were
    // All of IPv4, and of IPv6 where there is one
    let everywhere = |ip| said(&format!("http://{ip}:{bedrock}, with NetherNet on UDP port {webrtc}"));
    assert!(everywhere("[::]") || everywhere("0.0.0.0"), "{log:#?}");
    let address = SocketAddr::from(([127, 0, 0, 1], bedrock));
    let status = signaling_status(address).await;
    assert!(status.starts_with("HTTP/1.1 200 ") && status.contains("Example"), "{status}");
    for port in [bedrock, webrtc] {
        assert!(UdpSocket::bind(("127.0.0.1", port)).is_err(), "UDP port {port} is in use");
    }
    let health = program(folder.path()).args(ARGUMENTS).arg("--health").output().await.unwrap();
    assert!(health.status.success(), "{health:?}");

    let mut players = Vec::new();
    for (transport, name) in [(Transport::RakNet, "Steve"), (Transport::NetherNet, "Alex")] {
        let player = Player::new(name);
        let xuid = player.xuid.clone();
        let options = Options {
            server: address,
            transport,
            version: NEWEST,
            keeps: Keeps::Nothing,
            keeps_blocks: false,
            downloads_packs: false,
            is_original: false,
            answers_at_once: false,
        };
        let client = Client::join(player, &options).await.unwrap();
        let arrival = arrivals.recv().await.unwrap();
        assert!(arrival.address.ip().is_loopback() && arrival.address.port() != 0, "{}", arrival.address);
        assert_eq!(arrival.host, "127.0.0.1", "the host the player joined at");
        let fields: Vec<_> = arrival.identity.split('\0').collect();
        assert_eq!(fields.len(), 12, "{fields:?}");
        assert_eq!((fields[1], fields[2], fields[7]), (name, &*xuid, "127.0.0.1"));
        client.walk_to(10.5, 8.5).await.unwrap();
        players.push(client);
    }
    assert_eq!(server.online(), 2);
    assert!(players.iter().all(|player| !player.has_ended()));

    // The host would stop the program if it closed this
    ingress.set_nonblocking(true).unwrap();
    let nothing = std::io::Read::read(&mut &ingress, &mut [0]).unwrap_err();
    assert_eq!(nothing.kind(), std::io::ErrorKind::WouldBlock);

    // SIGTERM sends everybody away and ends with 0
    let id = geyserite.id().unwrap().to_string();
    assert!(Command::new("kill").args(["-TERM", &id]).status().await.unwrap().success());
    let rest = async {
        while let Ok(Some(line)) = lines.next_line().await {
            log.push(line);
        }
    };
    let ended = timeout(SHUTDOWN_TIMEOUT, async { tokio::join!(geyserite.wait(), rest) }).await;
    assert_eq!(ended.expect("it ends in time").0.unwrap().code(), Some(0));
    timeout(PATIENCE, async {
        while !players.iter().all(Client::has_ended) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the players were sent away");
    assert!(log.iter().all(|line| line.len() < LONGEST_LINE));
    // Neither the addresses nor the names of players are in there
    assert!(!log.iter().any(|line| line.contains("Steve") || line.contains("Alex")), "{log:#?}");
}

/// The host takes 0 for a wanted end. After any other code it starts the program again.
#[tokio::test]
async fn a_start_that_fails_does_not_look_like_a_wanted_end() {
    let taken = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let bedrock = taken.local_addr().unwrap().port();
    let _taken = UdpSocket::bind(("127.0.0.1", bedrock)).unwrap();
    let folder = folder(bedrock, free_port(), 1);
    let ended = timeout(PATIENCE, start(folder.path()).0.wait_with_output()).await.unwrap().unwrap();
    assert_eq!(ended.status.code(), Some(1), "{ended:?}");
}

/// An image build can check that the program starts, and which Geyser it is, without starting it.
#[tokio::test]
async fn tells_an_image_build_what_it_is() {
    let folder = tempfile::tempdir().unwrap();
    let help = program(folder.path()).args(["-Xmx512m", "--help"]).output().await.unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8(help.stdout).unwrap().contains("Usage: [java -jar] Geyser.jar [opts]"));

    let file = std::fs::read(env!("CARGO_BIN_EXE_geyserite")).unwrap();
    let after = |name: &[u8]| {
        let start =
            file.windows(name.len()).position(|bytes| bytes == name).expect("in the file") + name.len();
        &file[start..start + 60]
    };
    let commit = after(b"git.commit.id=");
    assert!(commit[..40].iter().all(u8::is_ascii_hexdigit) && commit[40] == b'\n', "{commit:?}");
    let version = after(b"git.build.version=").split(|byte| b"\0\n\"\\".contains(byte)).next().unwrap();
    assert!(version.starts_with(b"2."), "{version:?}");
}
