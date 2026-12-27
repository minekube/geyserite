//! What a connection needs on the heap of the proxy: after connecting, during a join and long after it
//!
//! Only this side of the connections is counted, as the clients run in threads of their own.

#![expect(clippy::unwrap_used, reason = "it is a test")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use bedrock_protocol_rs::network::nethernet::{
    AnyToken, NetherNetConfig, NetherNetListener, OperatorIdentity, ResponseHeaders, ServerStatus, StunServers,
};
use bedrock_protocol_rs::network::{Connection, IpRangeSet, Listener, ListenerConfig, RakNetConfig};
use bytes::Bytes;
use futures::future::join_all;
use geyserite_test_harness::client::Player;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc;
use tokio::time::sleep;

/// So few that a slow machine keeps up with all of them
const CLIENTS: usize = 5;
/// The most
const MANY: usize = 50;
/// What the chunks of a join are, compressed
const BATCHES: usize = 289;
const BATCH_SIZE: usize = 14_500;

struct ServerHeap;

struct Heap {
    used: AtomicIsize,
    most: AtomicIsize,
}

/// Of each transport, as both are measured at the same time
static HEAPS: [Heap; 2] = [const { Heap { used: AtomicIsize::new(0), most: AtomicIsize::new(0) } }; 2];

thread_local! {
    static COUNTS_IN: Cell<Option<&'static Heap>> = const { Cell::new(None) };
}

fn count(change: isize) {
    if let Some(heap) = COUNTS_IN.try_with(Cell::get).ok().flatten() {
        let used = heap.used.fetch_add(change, Ordering::Relaxed) + change;
        heap.most.fetch_max(used, Ordering::Relaxed);
    }
}

// SAFETY: everything is done by the allocator of the system
unsafe impl GlobalAlloc for ServerHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        // SAFETY: the caller promised what the allocator of the system wants
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        // SAFETY: the caller promised what the allocator of the system wants
        unsafe { System.dealloc(memory, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: ServerHeap = ServerHeap;

fn status() -> ServerStatus {
    ServerStatus {
        motd: String::new(),
        sub_motd: String::new(),
        protocol: 1,
        version: "1".to_owned(),
        players: 0,
        max_players: 1,
        self_signed_auth: true,
    }
}

/// Listens and hands over who connects. Runs in the threads that are counted.
async fn listen(nethernet: bool, address: mpsc::Sender<SocketAddr>, connected: mpsc::Sender<Arc<Connection>>) {
    let any = "127.0.0.1:0".parse().unwrap();
    if nethernet {
        let config = NetherNetConfig {
            signaling_address: any,
            webrtc_address: any,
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
            identity: OperatorIdentity::generate("Test"),
            trust: Arc::new(AnyToken),
            status: Box::new(|_| status()),
            on_join_failed: Box::new(|_| {}),
            log_addresses: Box::new(|| false),
        };
        let mut listener = NetherNetListener::bind(config).await.unwrap();
        address.send(listener.signaling_address()).await.unwrap();
        while let Ok(connection) = listener.accept().await {
            connected.send(Arc::new(connection)).await.unwrap();
        }
    } else {
        let config = RakNetConfig {
            transport: ListenerConfig::default(),
            broadcast_port: 0,
            status: Box::new(|_| status()),
            is_proxy: Box::new(|_| true),
            accepts: Box::new(|_, _| true),
        };
        let mut listener = Listener::bind(any, config).await.unwrap();
        address.send(listener.address()).await.unwrap();
        while let Ok(connection) = listener.accept().await {
            connected.send(Arc::new(connection)).await.unwrap();
        }
    }
}

async fn connect(nethernet: bool, server: SocketAddr, index: usize) -> Connection {
    if nethernet {
        let player = Player::new(&format!("Player{index}"));
        Connection::connect_nethernet(server, &player.key, &player.claims().unwrap()).await.unwrap()
    } else {
        Connection::connect_raknet(server).await.unwrap()
    }
}

/// Kilobytes of one connection: connected, at most while everything is sent, long after that, and
/// once it is closed
fn measure(nethernet: bool, count: usize) -> [isize; 4] {
    let heap = &HEAPS[usize::from(nethernet)];
    let server: Runtime = Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .on_thread_start(|| COUNTS_IN.set(Some(heap)))
        .build()
        .unwrap();
    let (address, mut addresses) = mpsc::channel(1);
    let (sender, mut connected) = mpsc::channel(count + 1);
    server.spawn(listen(nethernet, address, sender));
    let clients = Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    clients.block_on(async {
        let address = addresses.recv().await.unwrap();
        // The first one also pays for what all of them share
        let first = connect(nethernet, address, count).await;
        let first_there = connected.recv().await.unwrap();
        sleep(Duration::from_secs(3)).await;
        let before = heap.used.load(Ordering::Relaxed);
        let each = |used: isize| (used - before) / count as isize / 1000;

        let (mut here, mut there) = (Vec::new(), Vec::new());
        for index in 0..count {
            here.push(connect(nethernet, address, index).await);
            there.push(connected.recv().await.unwrap());
        }
        sleep(Duration::from_secs(3)).await;
        let idle = each(heap.used.load(Ordering::Relaxed));

        heap.most.store(0, Ordering::Relaxed);
        for connection in &there {
            let connection = connection.clone();
            server.spawn(async move {
                for index in 0..BATCHES {
                    connection.send_raw(Bytes::from(vec![index as u8; BATCH_SIZE])).await.unwrap();
                }
            });
        }
        join_all(here.iter().map(|connection| async move {
            for index in 0..BATCHES {
                let batch = connection.recv_raw().await.unwrap();
                assert!(batch.len() == 1 && batch[0].len() == BATCH_SIZE && batch[0][0] == index as u8);
            }
        }))
        .await;
        let most = each(heap.most.load(Ordering::Relaxed));
        sleep(Duration::from_secs(3)).await;
        let after = each(heap.used.load(Ordering::Relaxed));
        join_all(here.iter().map(Connection::close)).await;
        // The other side has to let go of it as well, as a session does
        for connection in &there {
            while connection.recv_raw().await.is_ok() {}
        }
        // In a thread that is counted, as what a session frees
        server.spawn(async move { drop(there) }).await.unwrap();
        sleep(Duration::from_secs(8)).await;
        let closed = each(heap.used.load(Ordering::Relaxed));
        drop((first, first_there));
        [idle, most, after, closed]
    })
}

#[test]
fn a_connection_gives_back_what_a_join_needs() {
    let measured = thread::scope(|scope| {
        [("NetherNet", true), ("RakNet", false)]
            .map(|(name, nethernet)| (name, scope.spawn(move || measure(nethernet, CLIENTS))))
            .map(|(name, measuring)| (name, measuring.join().unwrap()))
    });
    for (name, [idle, most, after, closed]) in measured {
        println!("{name}: {idle} KB idle, {most} at most in a join, {after} after it, {closed} once it is closed");
        assert!(closed <= 2, "{closed} KB of a connection stay");
    }
}

/// `cargo test -p geyserite-test-harness --test connection_memory -- --ignored --nocapture`
#[test]
#[ignore = "takes minutes"]
fn many_connections_cost_as_much_as_few() {
    for (name, nethernet) in [("NetherNet", true), ("RakNet", false)] {
        for count in [1, 10, MANY] {
            println!("{name}, {count}: KB of each, idle, in a join, after it, closed: {:?}", measure(nethernet, count));
        }
    }
}
