//! What happens before the memory of the process runs out
//!
//! No Java counterpart: there a full heap costs one packet or one player. Here the kernel ends the process, and
//! with it the game of everybody. So while there is little left, everything that is free is given back to the
//! system, and if that isn't enough, the player with the most waiting data has to leave. Everybody can always join.
//!
//! The limit is that of the container. The environment variable `GEYSER_MEMORY_LIMIT` takes its place, such as
//! `64m`, `1g` or `none`. It is needed if something else runs in the same container: the limit is for both of
//! them, and only our own memory counts then.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::geyser::Geyser;
use crate::privacy::runtime_detail;
use crate::session::GeyserSession;

const LIMIT_VARIABLE: &str = "GEYSER_MEMORY_LIMIT";

/// Reading what is in use takes some microseconds, so that isn't done with every tick of every player
const CHECK_INTERVAL: Duration = Duration::from_millis(250);

/// How much may be in use before what is free is given back, and when that ends, in percent
const SHORT: u64 = 75;
const SHORT_NO_MORE: u64 = 70;
/// How often that happens. The allocator needs the memory again if somebody joins, so not all the time.
const BETWEEN_RELEASES: Duration = Duration::from_secs(10);
/// How much may be in use before somebody has to leave, and when that ends
const DISCONNECT: u64 = 90;
const DISCONNECT_NO_MORE: u64 = 85;

/// How long it takes until something helped: that memory is given back, or that somebody has to leave
const UNTIL_IT_HELPS: Duration = Duration::from_secs(1);
/// Whoever has less waiting than this doesn't have to leave, as that would help nobody
const WORTH_IT: usize = 64 * 1024;

/// The memory the process may use, `None` if nobody limits it
pub fn limit() -> Option<u64> {
    WATCH.as_ref().map(|watch| watch.limit)
}

/// Looks how much memory is left if that is due, and does something about it. No session may be locked.
pub(crate) fn check() {
    let Some(watch) = &*WATCH else { return };
    if watch.is_due() {
        watch.check(&|| Geyser::try_instance().map(|geyser| geyser.session_manager().all_sessions()).unwrap_or_default());
    }
}

/// How much of the limit is in use, and what is done about it, for the statistics
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryStatus {
    pub limit: u64,
    pub used: u64,
    /// What is free is given back to the system
    pub is_short: bool,
    /// Players have to leave
    pub disconnects: bool,
}

pub fn status() -> Option<MemoryStatus> {
    let watch = WATCH.as_ref()?;
    let (used, state) = (watch.used()?, watch.state.lock());
    Some(MemoryStatus { limit: watch.limit, used, is_short: state.is_short, disconnects: state.disconnects })
}

static WATCH: LazyLock<Option<Watch>> = LazyLock::new(|| {
    // The tests share their machine
    if cfg!(test) {
        return None;
    }
    let watch = Watch::find(std::env::var(LIMIT_VARIABLE).ok().as_deref(), Path::new("/"))?;
    tracing::info!(
        "The memory limit is {} MiB, {}",
        watch.limit / MIB,
        if watch.cgroup.is_some() { "as for the container" } else { "as set by GEYSER_MEMORY_LIMIT" }
    );
    Some(watch)
});

const MIB: u64 = 1024 * 1024;

struct Watch {
    limit: u64,
    /// Who else counts for the limit. Missing if it was set, then only this process does.
    cgroup: Option<Cgroup>,
    started: Instant,
    /// Milliseconds after the start
    next_check: AtomicU64,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    is_short: bool,
    disconnects: bool,
    /// When memory was given back
    released: Option<Instant>,
    /// When something was done that takes a moment to help
    last: Option<Instant>,
}

impl Watch {
    fn new(limit: u64, cgroup: Option<Cgroup>) -> Self {
        Self { limit, cgroup, started: Instant::now(), next_check: AtomicU64::new(0), state: Mutex::default() }
    }

    fn find(setting: Option<&str>, root: &Path) -> Option<Self> {
        match setting.map(parse) {
            Some(Some(Setting::Unlimited)) => return None,
            Some(Some(Setting::Bytes(limit))) => return Some(Self::new(limit, None)),
            Some(None) => tracing::warn!("{LIMIT_VARIABLE} is ignored: it is no size such as 64m or 1g, and not none"),
            None => {}
        }
        let (limit, cgroup) = Cgroup::find(root)?;
        Some(Self::new(limit, Some(cgroup)))
    }

    /// Only one of all the sessions gets to look
    fn is_due(&self) -> bool {
        let now = self.started.elapsed().as_millis() as u64;
        let due = self.next_check.load(Ordering::Relaxed);
        let next = now + CHECK_INTERVAL.as_millis() as u64;
        now >= due && self.next_check.compare_exchange(due, next, Ordering::Relaxed, Ordering::Relaxed).is_ok()
    }

    /// The bytes in use that count for the limit
    fn used(&self) -> Option<u64> {
        let own = own_bytes()?;
        let Some(cgroup) = &self.cgroup else { return Some(own) };
        let all = cgroup.used().unwrap_or(own).max(own);
        // If most of it belongs to somebody else, nothing that we do helps
        Some(if own >= all / 2 { all } else { own })
    }

    fn check(&self, sessions: &dyn Fn() -> Vec<Arc<GeyserSession>>) {
        if let Some(used) = self.used() {
            self.react(used, Instant::now(), sessions, &release);
        }
    }

    fn react(&self, used: u64, now: Instant, sessions: &dyn Fn() -> Vec<Arc<GeyserSession>>, release: &dyn Fn()) {
        let percent = used.saturating_mul(100) / self.limit.max(1);
        let in_use = || format!("{} of {} MiB of memory are in use", used / MIB, self.limit / MIB);
        let mut state = self.state.lock();
        if !state.is_short && percent >= SHORT {
            state.is_short = true;
            tracing::info!("{}. What is free is given back until it is less than {SHORT_NO_MORE} %.", in_use());
        } else if state.is_short && percent < SHORT_NO_MORE {
            state.is_short = false;
            tracing::info!("{}, which is enough again.", in_use());
        }
        let is_old = |time: Option<Instant>, age| time.is_none_or(|time| now.duration_since(time) >= age);
        if state.is_short && is_old(state.released, BETWEEN_RELEASES) {
            (state.released, state.last) = (Some(now), Some(now));
            release();
        }
        if !state.disconnects && percent >= DISCONNECT {
            state.disconnects = true;
            tracing::warn!("{}. Players with much waiting data have to leave until it is less than {DISCONNECT_NO_MORE} %.", in_use());
        } else if state.disconnects && percent < DISCONNECT_NO_MORE {
            state.disconnects = false;
            tracing::info!("{}. Nobody has to leave anymore.", in_use());
        }
        if !state.disconnects || !is_old(state.last, UNTIL_IT_HELPS) {
            return;
        }
        let waiting = sessions().into_iter().filter(|session| !session.is_closed());
        let most = waiting.map(|session| (waiting_bytes(&session), session)).max_by_key(|(bytes, _)| *bytes);
        if let Some((bytes, session)) = most.filter(|(bytes, _)| *bytes >= WORTH_IT) {
            state.last = Some(now);
            send_away(session, bytes);
        }
    }
}

/// Gives back what the allocator keeps, which only the program knows how to. Not in this thread, as others would wait.
fn release() {
    if let Some(geyser) = Geyser::try_instance() {
        tokio::task::spawn_blocking(|| geyser.bootstrap().release_memory());
    }
}

/// The bytes that wait for something in a session
fn waiting_bytes(session: &GeyserSession) -> usize {
    let to_server = session.downstream().read().as_ref().map_or(0, |downstream| downstream.queued_bytes());
    session.event_loop().waiting_bytes() + session.upstream().read().unsent_bytes() + to_server
}

/// Not in the task that found this out: it belongs to another session, and its locks may take a while
fn send_away(session: Arc<GeyserSession>, bytes: usize) {
    tokio::spawn(async move {
        tracing::warn!(
            "Disconnecting {}, for whom {:.1} MiB wait",
            runtime_detail(&session.bedrock_username()),
            bytes as f64 / MIB as f64
        );
        session.disconnect("This server has too little memory, and too much was waiting for you.");
        // Normally the client has some time to get everything, but that is what takes the memory
        tokio::time::sleep(UNTIL_IT_HELPS / 2).await;
        session.upstream().read().forcibly_close();
    });
}

#[derive(Debug, PartialEq, Eq)]
enum Setting {
    Unlimited,
    Bytes(u64),
}

/// Reads a size like Docker does, with `b`, `k`, `m` or `g` behind the number
fn parse(text: &str) -> Option<Setting> {
    let text = text.trim().to_ascii_lowercase();
    if text == "none" {
        return Some(Setting::Unlimited);
    }
    let digits = text.trim_end_matches(|c: char| !c.is_ascii_digit());
    let unit = match &text[digits.len()..] {
        "" | "b" => 1,
        "k" | "kb" | "kib" => 1 << 10,
        "m" | "mb" | "mib" => 1 << 20,
        "g" | "gb" | "gib" => 1 << 30,
        _ => return None,
    };
    digits.parse::<u64>().ok()?.checked_mul(unit).filter(|bytes| *bytes > 0).map(Setting::Bytes)
}

/// A group of processes that Linux limits together, such as a container
struct Cgroup {
    usage: PathBuf,
    statistics: PathBuf,
    /// What the files that the system can read again are called in the statistics
    files: [&'static str; 2],
    /// Who has used it last, to only say once that it can't be read
    failed: OnceLock<()>,
}

impl Cgroup {
    /// The smallest limit of the groups this process is in, which can be in each other
    fn find(root: &Path) -> Option<(u64, Self)> {
        let own = fs::read_to_string(root.join("proc/self/cgroup")).ok()?;
        let mounted = root.join("sys/fs/cgroup");
        let groups = own.lines().filter_map(|line| {
            let mut parts = line.splitn(3, ':').skip(1);
            let (controllers, path) = (parts.next()?, parts.next()?);
            if controllers.is_empty() {
                let files = ["memory.max", "memory.current", "inactive_file", "active_file"];
                Some((mounted.clone(), path, files))
            } else if controllers.split(',').any(|controller| controller == "memory") {
                let files =
                    ["memory.limit_in_bytes", "memory.usage_in_bytes", "total_inactive_file", "total_active_file"];
                Some((mounted.join("memory"), path, files))
            } else {
                None
            }
        });
        let limits = groups.flat_map(|(mounted, path, [limit, usage, inactive, active])| {
            // In a container its own group is at the top, even if the path is the one outside of it
            let path = Path::new(path.trim_start_matches('/'));
            path.ancestors().map(|group| mounted.join(group)).collect::<Vec<_>>().into_iter().filter_map(move |group| {
                // Without a limit it is "max", or a number that no machine has
                let limit: u64 = fs::read_to_string(group.join(limit)).ok()?.trim().parse().ok()?;
                let cgroup = Self {
                    usage: group.join(usage),
                    statistics: group.join("memory.stat"),
                    files: [inactive, active],
                    failed: OnceLock::new(),
                };
                (limit > 0 && limit < 1 << 50).then_some((limit, cgroup))
            })
        });
        limits.min_by_key(|(limit, _)| *limit)
    }

    /// The bytes that are in use and that the system can't take back. That includes what the kernel keeps for the
    /// sockets, but not the files it could read again.
    fn used(&self) -> Option<u64> {
        let read = || {
            let usage: u64 = fs::read_to_string(&self.usage).ok()?.trim().parse().ok()?;
            let statistics = fs::read_to_string(&self.statistics).ok()?;
            let files = statistics.lines().filter_map(|line| line.split_once(' '));
            let files = files.filter(|(name, _)| self.files.contains(name));
            Some(usage.saturating_sub(files.filter_map(|(_, bytes)| bytes.parse::<u64>().ok()).sum()))
        };
        let used = read();
        if used.is_none() {
            self.failed.get_or_init(|| tracing::warn!("The memory of the container can not be read, only our own counts"));
        }
        used
    }
}

/// The memory of this process that the system can't take back
fn own_bytes() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let statm = fs::read_to_string("/proc/self/statm").ok()?;
        let mut pages = statm.split(' ').skip(1).map_while(|pages| pages.parse::<u64>().ok());
        let (resident, shared) = (pages.next()?, pages.next()?);
        // SAFETY: only reads a constant of the system
        let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        Some(resident.saturating_sub(shared) * u64::try_from(page_size).ok()?)
    }
    #[cfg(not(target_os = "linux"))]
    crate::statistics::resident_bytes()
}

#[cfg(test)]
mod tests {
    use geyserite_api::GeyserConnection;

    use super::*;

    #[test]
    fn sizes_are_written_as_for_docker() {
        for (text, bytes) in [("64m", 64 * MIB), ("1g", 1024 * MIB), (" 512K ", 512 * 1024), ("100", 100), ("7MiB", 7 * MIB)] {
            assert_eq!(parse(text), Some(Setting::Bytes(bytes)), "{text}");
        }
        assert_eq!(parse("none"), Some(Setting::Unlimited));
        for text in ["", "0", "-1", "m", "1t", "64 m b", "99999999999g"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    /// A system with these files
    fn system(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, content) in files {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        root
    }

    #[test]
    fn a_container_has_the_smallest_of_its_limits() {
        let version_2 = system(&[
            ("proc/self/cgroup", "0::/pod/container\n"),
            ("sys/fs/cgroup/pod/container/memory.max", "max\n"),
            ("sys/fs/cgroup/pod/memory.max", "67108864\n"),
            ("sys/fs/cgroup/pod/memory.current", "50000000\n"),
            ("sys/fs/cgroup/pod/memory.stat", "anon 1\nfile 9000000\ninactive_file 8000000\nactive_file 1000000\n"),
        ]);
        let (limit, cgroup) = Cgroup::find(version_2.path()).unwrap();
        assert_eq!((limit, cgroup.used()), (67108864, Some(41000000)));

        // The container can't see the path that its group has outside
        let version_1 = system(&[
            ("proc/self/cgroup", "5:cpu,cpuacct:/docker/1\n4:hugetlb,memory:/docker/1\n0::/docker/1\n"),
            ("sys/fs/cgroup/memory/memory.limit_in_bytes", "268435456\n"),
            ("sys/fs/cgroup/memory/memory.usage_in_bytes", "100\n"),
            ("sys/fs/cgroup/memory/memory.stat", "inactive_file 99\ntotal_inactive_file 20\ntotal_active_file 10\n"),
        ]);
        let (limit, cgroup) = Cgroup::find(version_1.path()).unwrap();
        assert_eq!((limit, cgroup.used()), (268435456, Some(70)));

        let unlimited = system(&[
            ("proc/self/cgroup", "4:memory:/\n0::/\n"),
            ("sys/fs/cgroup/memory.max", "max\n"),
            ("sys/fs/cgroup/memory/memory.limit_in_bytes", "9223372036854771712\n"),
        ]);
        assert!(Cgroup::find(unlimited.path()).is_none());
        assert!(Cgroup::find(system(&[]).path()).is_none());

        // What is set takes its place
        let limit = |setting| Watch::find(setting, version_2.path()).map(|watch| (watch.limit, watch.cgroup.is_some()));
        assert_eq!(limit(None), Some((67108864, true)));
        assert_eq!(limit(Some("1g")), Some((1024 * MIB, false)));
        assert_eq!(limit(Some("none")), None);
        assert_eq!(limit(Some("nonsense")), Some((67108864, true)));
    }

    #[test]
    fn what_belongs_to_somebody_else_does_not_count() {
        let own = own_bytes().unwrap();
        assert!(own > MIB);
        let used = |all: u64| {
            let system = system(&[
                ("proc/self/cgroup", "0::/\n"),
                ("sys/fs/cgroup/memory.max", "1000\n"),
                ("sys/fs/cgroup/memory.current", &all.to_string()),
                ("sys/fs/cgroup/memory.stat", ""),
            ]);
            Watch::find(None, system.path()).unwrap().used().unwrap()
        };
        assert_eq!(used(own + MIB) / MIB, own / MIB + 1);
        // Other tests allocate in the meantime
        assert!(used(own * 100) < own * 50);
    }

    #[test]
    fn it_only_looks_now_and_then() {
        let watch = Watch::new(100, None);
        assert!(watch.is_due());
        assert!(!(0..1000).any(|_| watch.is_due()));
        std::thread::sleep(CHECK_INTERVAL + Duration::from_millis(10));
        assert!(watch.is_due());
    }

    /// `cargo test -p geyserite-core --release --lib what_a_look_costs -- --ignored --nocapture`
    #[test]
    #[ignore = "measures"]
    fn what_a_look_costs() {
        let watch = Watch::find(None, Path::new("/")).unwrap_or_else(|| Watch::new(u64::MAX, None));
        let time = |count: u32, look: &dyn Fn()| {
            let start = Instant::now();
            (0..count).for_each(|_| look());
            start.elapsed() / count
        };
        println!("reading what is in use: {:?}", time(2000, &|| _ = std::hint::black_box(watch.used())));
        watch.is_due();
        println!("if it isn't due: {:?}", time(1_000_000, &|| _ = std::hint::black_box(watch.is_due())));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn who_has_the_most_waiting_has_to_leave_and_the_others_stay() {
        let watch = Watch::new(100, None);
        let mut sessions = vec![];
        let mut blocked = vec![];
        for waiting in [0, 1024 * 1024, 200 * 1024] {
            let session = GeyserSession::shared_for_test().await;
            session.start_event_loop();
            let (go_on, is_blocked) = std::sync::mpsc::channel::<()>();
            if waiting > 0 {
                session.execute_in_event_loop(move |_| _ = is_blocked.recv());
                session.execute_packet_in_event_loop(waiting, |_| {});
            }
            blocked.push(go_on);
            sessions.push(session);
        }
        let all = sessions.clone();
        let start = Instant::now();
        let released = std::cell::Cell::new(0);
        let step = |used, milliseconds| {
            let release = || released.set(released.get() + 1);
            watch.react(used, start + Duration::from_millis(milliseconds), &|| all.clone(), &release);
            let state = watch.state.lock();
            (state.is_short, state.disconnects)
        };
        let closed = || sessions.iter().map(|session| session.is_closed()).collect::<Vec<_>>();
        let a_moment = || tokio::time::sleep(Duration::from_millis(100));

        assert_eq!((step(74, 0), released.get()), ((false, false), 0));
        // Memory is given back first, and nobody has to leave before that can have helped
        assert_eq!((step(90, 0), released.get()), ((true, true), 1));
        a_moment().await;
        assert_eq!(closed(), [false; 3]);
        // Neither changes with every byte
        assert_eq!(step(85, 500), (true, true));
        assert_eq!(step(84, 500), (true, false));
        assert_eq!(step(70, 500), (true, false));
        assert_eq!(step(69, 500), (false, false));
        // Not all the time
        assert_eq!((step(89, 1500), released.get()), ((true, false), 1));

        assert_eq!(step(90, 1500), (true, true));
        a_moment().await;
        assert_eq!(closed(), [false, true, false]);
        // It takes a moment until that helps
        assert_eq!(step(95, 2400), (true, true));
        a_moment().await;
        assert_eq!(closed(), [false, true, false]);
        assert_eq!(step(85, 2600), (true, true));
        a_moment().await;
        assert_eq!(closed(), [false, true, true]);
        // Nothing waits for the last one, so that would help nobody
        assert_eq!((step(99, 9000), released.get()), ((true, true), 1));
        assert_eq!((step(99, 10_000), released.get()), ((true, true), 2));
        assert_eq!(step(99, 12_000), (true, true));
        a_moment().await;
        assert_eq!(closed(), [false, true, true]);
        assert_eq!(step(10, 12_000), (false, false));
    }
}
