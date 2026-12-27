//! Measures what a NetherNet connection holds on the side of the server.
//!
//! `cargo bench -p bedrock-protocol-rs --features test-utils --bench nethernet_memory -- [--players 10] [--megabytes 3] [--seconds 20] [--owners]`
//!
//! Every client joins, gets as much as a world is, and stands around then. At the end all leave and join again
//! three times. The clients run in a second process, so that what they need isn't counted. `--owners` shows the
//! call stacks of what stays, which takes time and memory itself, and ends before anyone leaves.

#![expect(
    clippy::disallowed_methods,
    clippy::exit,
    clippy::print_stdout,
    clippy::unwrap_used,
    reason = "it is a benchmark"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use bedrock_protocol_rs::network::nethernet::{
    AnyToken, NetherNetConfig, NetherNetListener, OperatorIdentity, ResponseHeaders, ServerStatus, StunServers,
};
use bedrock_protocol_rs::network::{Connection, IpRangeSet};
use bytes::Bytes;
use p384::ecdsa::SigningKey;
use p384::elliptic_curve::Generate;
use p384::pkcs8::EncodePublicKey;

static LIVE: AtomicIsize = AtomicIsize::new(0);
static ALLOCATIONS: AtomicIsize = AtomicIsize::new(0);
static WATCHED: AtomicBool = AtomicBool::new(false);
/// Milliseconds the slowest world took, until nothing of it waited any more
static SLOWEST: AtomicU64 = AtomicU64::new(0);
static WORLDS: AtomicUsize = AtomicUsize::new(0);
type Owners = HashMap<usize, (usize, Box<[*mut c_void]>)>;
struct Shared(Owners);
// SAFETY: the addresses of functions are only compared and resolved
unsafe impl Send for Shared {}
static OWNERS: Mutex<Option<Shared>> = Mutex::new(None);

struct Counting;

#[global_allocator]
static HEAP: Counting = Counting;

// SAFETY: everything is done by the allocator of the system
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller promised what the allocator of the system wants
        let pointer = unsafe { System.alloc(layout) };
        added(pointer, layout.size());
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller promised what the allocator of the system wants
        let pointer = unsafe { System.alloc_zeroed(layout) };
        added(pointer, layout.size());
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        removed(pointer, layout.size());
        // SAFETY: the caller promised what the allocator of the system wants
        unsafe { System.dealloc(pointer, layout) };
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        removed(pointer, layout.size());
        // SAFETY: the caller promised what the allocator of the system wants
        let pointer = unsafe { System.realloc(pointer, layout, new_size) };
        added(pointer, new_size);
        pointer
    }
}

fn added(pointer: *mut u8, size: usize) {
    LIVE.fetch_add(size as isize, Ordering::Relaxed);
    ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
    once(|| {
        let mut stack = Vec::new();
        backtrace::trace(|frame| {
            stack.push(frame.ip());
            stack.len() < 48
        });
        let mut owners = OWNERS.lock().unwrap();
        owners.get_or_insert_with(|| Shared(HashMap::new())).0.insert(pointer as usize, (size, stack.into()));
    });
}

fn removed(pointer: *mut u8, size: usize) {
    LIVE.fetch_sub(size as isize, Ordering::Relaxed);
    ALLOCATIONS.fetch_sub(1, Ordering::Relaxed);
    once(|| _ = OWNERS.lock().unwrap().as_mut().map(|owners| owners.0.remove(&(pointer as usize))));
}

/// Only while owners are watched, and not for what this allocates itself
fn once(action: impl FnOnce()) {
    thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
    if WATCHED.load(Ordering::Relaxed) && !BUSY.try_with(|busy| busy.replace(true)).unwrap_or(true) {
        action();
        BUSY.set(false);
    }
}

fn print_owners(connections: usize) {
    WATCHED.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(200));
    let owners = OWNERS.lock().unwrap().take().map(|owners| owners.0).unwrap_or_default();
    let mut names = HashMap::<*mut c_void, Vec<String>>::new();
    let mut sites = HashMap::<String, (usize, usize)>::new();
    let mut crates = HashMap::<&str, usize>::new();
    const CRATES: [&str; 12] = [
        "sctp_proto",
        "dimpl",
        "is::",
        "str0m_rust_crypto",
        "str0m_proto",
        "str0m",
        "small_queue",
        "bedrock_protocol_rs",
        "hyper",
        "rustls",
        "tokio",
        "nethernet_memory",
    ];
    for (size, stack) in owners.into_values() {
        let mut found = Vec::new();
        for address in stack {
            let functions = names.entry(address).or_insert_with(|| {
                let mut names = Vec::new();
                backtrace::resolve(address, |symbol| {
                    names.extend(symbol.name().map(|name| format!("{name:#}:{}", symbol.lineno().unwrap_or(0))));
                });
                names
            });
            let is_known = |name: &&String| {
                let name = name.trim_start_matches(['<', '&']);
                CRATES.iter().any(|it| name.starts_with(it)) && !name.contains("nethernet_memory::")
            };
            found.extend(functions.iter().filter(is_known).cloned());
        }
        let first = found.first().map_or("", |name| name.trim_start_matches(['<', '&']));
        let owner = CRATES.into_iter().find(|it| first.starts_with(it)).unwrap_or("others");
        *crates.entry(owner).or_default() += size;
        found.truncate(6);
        let site = sites.entry(found.join("\n               ")).or_default();
        *site = (site.0 + size, site.1 + 1);
    }
    let kib = |bytes: usize| bytes as f64 / 1024.0 / connections as f64;
    let mut crates: Vec<_> = crates.into_iter().collect();
    crates.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    crates.iter().for_each(|(name, size)| println!("{:>8.2} KiB {name}", kib(*size)));
    let mut sites: Vec<_> = sites.into_iter().collect();
    sites.sort_by_key(|(_, (size, _))| std::cmp::Reverse(*size));
    for (functions, (size, count)) in sites.iter().take(70) {
        println!("{:>8.2} KiB {:>5.1} x {functions}", kib(*size), *count as f64 / connections as f64);
    }
}

fn number(name: &str, default: usize) -> usize {
    let args: Vec<String> = std::env::args().collect();
    let value = args.iter().position(|arg| arg == name).and_then(|index| args.get(index + 1));
    value.map_or(default, |value| value.parse().expect("a number"))
}

fn main() {
    let port = number("--peer-of-port", 0);
    let runtime =
        tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().expect("a runtime");
    if port != 0 {
        return runtime.block_on(clients(SocketAddr::from(([127, 0, 0, 1], port as u16))));
    }
    runtime.block_on(server());
    std::process::exit(0);
}

/// The second process: every line connects one more client, which sends as often as a real one does
async fn clients(server: SocketAddr) {
    let (lines, mut wanted) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            lines.send(line).expect("the clients run");
        }
        // Ends with the other process
        std::process::exit(0);
    });
    while wanted.recv().await.is_some() {
        tokio::spawn(async move {
            let key = SigningKey::generate();
            let public_key = key.verifying_key().to_public_key_der().expect("a key");
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("after 1970").as_secs();
            let claims = serde_json::json!({
                "cpk": base64::engine::general_purpose::STANDARD.encode(public_key.as_bytes()),
                "xid": "2535400000000001",
                "xname": "Player",
                "exp": now + 60,
            });
            let claims = claims.as_object().expect("an object").clone();
            let connection = Arc::new(Connection::connect_nethernet(server, &key, &claims).await.expect("it connects"));
            let reader = connection.clone();
            tokio::spawn(async move { while reader.recv_raw().await.is_ok() {} });
            let mut ticks = tokio::time::interval(Duration::from_millis(50));
            while connection.send_raw(Bytes::from(vec![7; 120])).await.is_ok() {
                ticks.tick().await;
            }
        });
    }
}

struct Clients(Mutex<ChildStdin>, Child);

impl Clients {
    fn start(server: SocketAddr) -> Self {
        let mut process = Command::new(std::env::current_exe().expect("this program"))
            .args(["--peer-of-port", &server.port().to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the second process");
        let output = BufReader::new(process.stdout.take().expect("its output"));
        std::thread::spawn(move || output.lines().map_while(Result::ok).for_each(|line| println!("client: {line}")));
        Self(Mutex::new(process.stdin.take().expect("its input")), process)
    }

    fn connect(&self) {
        writeln!(self.0.lock().unwrap(), "connect").expect("the second process runs");
    }
}

impl Drop for Clients {
    fn drop(&mut self) {
        let _ = self.1.kill();
    }
}

/// Sends `megabytes` like a world, then 20 small batches a second
async fn play(connection: Arc<Connection>, megabytes: usize) {
    let start = Instant::now();
    let reader = connection.clone();
    tokio::spawn(async move { while reader.recv_raw().await.is_ok() {} });
    for batch in 0..megabytes * 1024 / 30 {
        // Doesn't compress, and is what a few chunks have
        let noise = (0..30 * 1024u32).map(|index| (index.wrapping_mul(0x9E37_79B9) >> 13) as u8 ^ batch as u8);
        if connection.send_raw(noise.collect()).await.is_err() {
            return;
        }
        while connection.unsent_bytes() > 512 * 1024 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
    while connection.unsent_bytes() > 0 && !connection.is_closed() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    SLOWEST.fetch_max(start.elapsed().as_millis() as u64, Ordering::Relaxed);
    WORLDS.fetch_add(1, Ordering::Relaxed);
    let mut ticks = tokio::time::interval(Duration::from_millis(50));
    while connection.send_raw(Bytes::from(vec![5; 200])).await.is_ok() {
        ticks.tick().await;
    }
}

async fn server() {
    let (players, megabytes) = (number("--players", 10), number("--megabytes", 3));
    let mut listener = NetherNetListener::bind(config()).await.expect("a listener");
    let clients = Clients::start(listener.signaling_address());
    // What is only there once
    clients.connect();
    let first = Arc::new(listener.accept().await.expect("the client connects"));
    tokio::spawn(play(first.clone(), megabytes));
    tokio::time::sleep(Duration::from_secs(3)).await;

    WATCHED.store(std::env::args().any(|arg| arg == "--owners"), Ordering::SeqCst);
    let before = (LIVE.load(Ordering::Relaxed), ALLOCATIONS.load(Ordering::Relaxed));
    let report = |when: &str| {
        let (live, allocations) =
            (LIVE.load(Ordering::Relaxed) - before.0, ALLOCATIONS.load(Ordering::Relaxed) - before.1);
        let count = players as f64;
        println!(
            "{when:<24}{:>9.1} KiB in {:>6.0} allocations per connection",
            live as f64 / 1024.0 / count,
            allocations as f64 / count
        );
    };
    SLOWEST.store(0, Ordering::Relaxed);
    WORLDS.store(0, Ordering::Relaxed);
    let mut connections = join(&clients, &mut listener, players).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    report("connected");
    connections.iter().for_each(|connection| _ = tokio::spawn(play(connection.clone(), megabytes)));
    let step = number("--seconds", 20).div_ceil(4);
    for part in 1..=4 {
        tokio::time::sleep(Duration::from_secs(step as u64)).await;
        report(&format!("after {} seconds", part * step));
    }
    let open = connections.iter().filter(|connection| !connection.is_closed()).count();
    println!("{open} of {players} are open, {:?}", connections[0].nethernet_stats());
    println!("{} worlds sent, the slowest in {} ms", WORLDS.load(Ordering::Relaxed), SLOWEST.load(Ordering::Relaxed));
    if WATCHED.load(Ordering::Relaxed) {
        print_owners(players);
        return;
    }
    for round in 1..=3 {
        for connection in connections.drain(..) {
            connection.close().await;
        }
        tokio::time::sleep(Duration::from_secs(10)).await;
        report(&format!("round {round}, all left"));
        connections = join(&clients, &mut listener, players).await;
        connections.iter().for_each(|connection| _ = tokio::spawn(play(connection.clone(), megabytes)));
        tokio::time::sleep(Duration::from_secs(step as u64)).await;
        report(&format!("round {round}, all are back"));
    }
}

async fn join(clients: &Clients, listener: &mut NetherNetListener, players: usize) -> Vec<Arc<Connection>> {
    let mut connections = Vec::new();
    for _ in 0..players {
        clients.connect();
        connections.push(Arc::new(listener.accept().await.expect("the client connects")));
    }
    connections
}

fn config() -> NetherNetConfig {
    NetherNetConfig {
        signaling_address: "127.0.0.1:0".parse().expect("an address"),
        webrtc_address: "127.0.0.1:0".parse().expect("an address"),
        advertised_addresses: Vec::new(),
        stun_servers: StunServers::default(),
        https: None,
        response_headers: ResponseHeaders::default(),
        forwarded_for_proxies: IpRangeSet::default(),
        proxy_protocol_proxies: IpRangeSet::default(),
        media_relays: IpRangeSet::default(),
        prefer_proxied_address: false,
        throttle: None,
        on_join_throttled: Box::new(|_| {}),
        log_addresses: Box::new(|| false),
        identity: OperatorIdentity::generate("Geyser-Bench"),
        trust: Arc::new(AnyToken),
        status: Box::new(|_| ServerStatus {
            motd: "Bench".to_owned(),
            sub_motd: "Bench".to_owned(),
            protocol: 2169,
            version: "1.26.60".to_owned(),
            players: 0,
            max_players: 1,
            self_signed_auth: true,
        }),
        on_join_failed: Box::new(|failure| println!("{}", failure.message("A player"))),
    }
}
