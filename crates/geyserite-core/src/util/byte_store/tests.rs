use std::collections::BTreeSet;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::disk::Disk;
use super::space::PAGE;
use super::*;

const BUDGET: usize = 64 * 1024;

/// A disk that does what the test wants
#[derive(Default)]
struct TestDisk {
    data: Mutex<Vec<u8>>,
    writes: AtomicUsize,
    written_bytes: AtomicUsize,
    reads: AtomicUsize,
    /// Reads wait until it isn't anymore
    is_stuck: AtomicBool,
    /// Where somebody reads while it is stuck
    waiting: Mutex<BTreeSet<u64>>,
    is_full: AtomicBool,
    /// 0 if nobody knows it
    size: AtomicUsize,
    fails_to_write: AtomicBool,
    fails_to_sync: AtomicBool,
    fails_to_read: AtomicBool,
}

fn fail_if(fails: &AtomicBool) -> io::Result<()> {
    if fails.load(Ordering::Relaxed) {
        Err(io::ErrorKind::ReadOnlyFilesystem.into())
    } else {
        Ok(())
    }
}

impl Disk for Arc<TestDisk> {
    fn read(&self, buffer: &mut [u8], position: u64) -> io::Result<()> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        while self.is_stuck.load(Ordering::Acquire) {
            self.waiting.lock().insert(position);
            std::thread::sleep(Duration::from_millis(1));
        }
        fail_if(&self.fails_to_read)?;
        let position = position as usize;
        let data = self.data.lock();
        let bytes = data.get(position..position + buffer.len()).ok_or(io::ErrorKind::UnexpectedEof)?;
        buffer.copy_from_slice(bytes);
        Ok(())
    }

    fn write(&self, bytes: &[u8], position: u64) -> io::Result<()> {
        self.writes.fetch_add(1, Ordering::Relaxed);
        // The system would have to read the other part of the page first
        assert_eq!((position % u64::from(PAGE), bytes.len() % PAGE as usize), (0, 0));
        fail_if(&self.fails_to_write)?;
        if self.is_full.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::StorageFull.into());
        }
        self.written_bytes.fetch_add(bytes.len(), Ordering::Relaxed);
        let position = position as usize;
        let mut data = self.data.lock();
        let end = data.len().max(position + bytes.len());
        data.resize(end, 0);
        data[position..position + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }

    fn sync(&self) -> io::Result<()> {
        fail_if(&self.fails_to_sync)
    }

    fn set_length(&self, length: u64) -> io::Result<()> {
        self.data.lock().resize(length as usize, 0);
        Ok(())
    }

    fn free(&self) -> io::Result<u64> {
        match self.size.load(Ordering::Relaxed) {
            0 => Err(io::ErrorKind::Unsupported.into()),
            size => Ok(size.saturating_sub(self.data.lock().len()) as u64),
        }
    }
}

#[test]
fn the_file_leaves_most_of_the_disk_to_others() {
    let (store, disk) = store(u32::MAX);
    disk.size.store(4 * 1024 * 1024, Ordering::Relaxed);
    let owned: Vec<_> = (0..4000u32).map(|index| store.add(&noise(index))).collect();
    store.sweep();
    let length = disk.data.lock().len();
    assert!(length > 900 * 1024 && length <= 1024 * 1024, "{length}");
    // Everything is still there, the rest in memory
    for (index, number) in owned.iter().enumerate() {
        assert!(store.read(*number).unwrap()[..] == noise(index as u32)[..]);
    }
}

/// 1000 bytes that nobody else has
fn noise(seed: u32) -> Vec<u8> {
    let mut noise = seed;
    std::iter::repeat_with(|| {
        noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (noise >> 24) as u8
    })
    .take(996)
    .chain(seed.to_le_bytes())
    .collect()
}

/// Nothing sweeps by itself here
fn store(maximum_length: u32) -> (ByteStore, Arc<TestDisk>) {
    let disk = Arc::new(TestDisk::default());
    let store = ByteStore::default();
    let (file, _) = ByteFile::new(BUDGET, Box::new(disk.clone()));
    assert!(store.use_file(file, maximum_length));
    (store, disk)
}

/// As long as a chunk, and each of them different
fn bytes(seed: u64) -> Vec<u8> {
    let mut random = StdRng::seed_from_u64(seed);
    let mut bytes = vec![0u8; random.gen_range(1500..3900)];
    random.fill(&mut bytes[..]);
    bytes
}

fn add(store: &ByteStore, seeds: std::ops::Range<u64>) -> Vec<(u32, u64)> {
    seeds.map(|seed| (store.add(&bytes(seed)), seed)).collect()
}

fn loaded(store: &ByteStore) -> usize {
    store.table.lock().loaded_bytes()
}

#[test]
fn nothing_is_written_while_there_is_room() {
    let (store, disk) = store(u32::MAX);
    add(&store, 0..10);
    store.sweep();
    assert_eq!((disk.writes.load(Ordering::Relaxed), store.table.lock().file_length()), (0, 0));
    assert!(!store.table.lock().has_work() && loaded(&store) > 0);
}

#[test]
fn a_file_that_does_not_keep_up_frees_no_memory() {
    assert!(!ByteStore::default().frees_memory());
    let (store, disk) = store(u32::MAX);
    assert!(store.frees_memory());
    // Nothing was written yet
    add(&store, 0..500);
    assert!(!store.frees_memory());
    store.sweep();
    assert!(store.frees_memory());
    disk.fails_to_write.store(true, Ordering::Relaxed);
    add(&store, 500..1000);
    store.sweep();
    assert!(!store.frees_memory());
}

#[test]
fn a_full_file_frees_no_memory() {
    let (store, _) = store(100_000);
    add(&store, 0..500);
    store.sweep();
    assert!(!store.frees_memory());
}

#[test]
fn all_bytes_are_the_same_after_they_were_in_the_file() {
    let (store, disk) = store(u32::MAX);
    let numbers = add(&store, 0..500);
    let all = loaded(&store);
    store.sweep();
    assert!(all > 1_000_000 && loaded(&store) <= BUDGET, "{all} {}", loaded(&store));
    for (number, seed) in &numbers {
        assert_eq!(*store.read(*number).unwrap(), bytes(*seed));
        if seed % 50 == 0 {
            store.sweep();
        }
    }
    store.sweep();
    assert!(loaded(&store) <= BUDGET);
    // The same bytes are shared without reading them
    let reads = disk.reads.load(Ordering::Relaxed);
    assert_eq!(add(&store, 0..500), numbers);
    assert_eq!(disk.reads.load(Ordering::Relaxed), reads);
}

#[test]
fn everything_is_written_only_once() {
    let (store, disk) = store(u32::MAX);
    // Two players each
    let numbers = add(&store, 0..200);
    assert_eq!(add(&store, 0..200), numbers);
    for _ in 0..5 {
        store.sweep();
        numbers.iter().for_each(|(number, _)| assert!(store.read(*number).is_some()));
    }
    store.sweep();
    let all: usize = numbers.iter().map(|(_, seed)| bytes(*seed).len()).sum();
    let written = disk.written_bytes.load(Ordering::Relaxed);
    assert!((all..all + PAGE as usize * 6).contains(&written), "{written} for {all}");
    // Many of them at once
    assert!(disk.writes.load(Ordering::Relaxed) < 20);
}

#[test]
fn what_is_read_stays_in_memory() {
    let (store, disk) = store(u32::MAX);
    let numbers = add(&store, 0..200);
    store.sweep();
    let (near, far) = numbers.split_at(5);
    for round in 0..20 {
        near.iter().for_each(|(number, _)| assert!(store.read(*number).is_some()));
        let reads = disk.reads.load(Ordering::Relaxed);
        far[round * 9..][..9].iter().for_each(|(number, _)| assert!(store.read(*number).is_some()));
        store.sweep();
        near.iter().for_each(|(number, _)| assert!(store.read(*number).is_some()));
        assert!(disk.reads.load(Ordering::Relaxed) - reads <= 9, "round {round}");
    }
}

#[test]
fn a_full_file_keeps_the_rest_in_memory() {
    const MAXIMUM: u32 = 300_000;
    let (store, disk) = store(MAXIMUM);
    let numbers = add(&store, 0..300);
    store.sweep();
    assert!(store.table.lock().file_length() <= MAXIMUM);
    assert!(loaded(&store) > 300_000);
    // Doesn't try again with every new one
    assert!(!store.table.lock().has_work());
    for (number, seed) in &numbers {
        assert_eq!(*store.read(*number).unwrap(), bytes(*seed));
    }
    // Once there is room again, it goes on
    numbers[..200].iter().for_each(|(number, _)| store.remove_owner(*number));
    let more = add(&store, 300..450);
    let writes = disk.writes.load(Ordering::Relaxed);
    store.sweep();
    assert!(disk.writes.load(Ordering::Relaxed) > writes);
    for (number, seed) in numbers[200..].iter().chain(&more) {
        assert_eq!(*store.read(*number).unwrap(), bytes(*seed));
    }
}

#[test]
fn a_disk_that_can_not_be_written_changes_nothing() {
    for number_of_failure in 0..3 {
        let (store, disk) = store(u32::MAX);
        let numbers = add(&store, 0..100);
        if number_of_failure > 0 {
            // Some were written before it broke
            store.sweep();
        }
        let more = add(&store, 100..200);
        let failure = if number_of_failure == 2 { &disk.fails_to_write } else { &disk.fails_to_sync };
        failure.store(true, Ordering::Relaxed);
        store.sweep();
        assert!(store.file.get().unwrap().has_failed());
        // Never again, also if it worked now
        failure.store(false, Ordering::Relaxed);
        let writes = disk.writes.load(Ordering::Relaxed);
        let last = add(&store, 200..300);
        store.sweep();
        assert_eq!(disk.writes.load(Ordering::Relaxed), writes);
        for (number, seed) in numbers.iter().chain(&more).chain(&last) {
            assert_eq!(*store.read(*number).unwrap(), bytes(*seed));
        }
    }
}

#[test]
fn a_full_disk_is_tried_again() {
    let (store, disk) = store(u32::MAX);
    let numbers = add(&store, 0..100);
    store.sweep();
    let length = store.table.lock().file_length();
    disk.is_full.store(true, Ordering::Relaxed);
    let more = add(&store, 100..200);
    let all = loaded(&store);
    store.sweep();
    store.try_again();
    assert!(loaded(&store) == all && !store.file.get().unwrap().has_failed());
    // Not with every new one
    assert!(!store.table.lock().has_work());
    disk.is_full.store(false, Ordering::Relaxed);
    store.try_again();
    assert!(loaded(&store) <= BUDGET);
    // The places of the ones that failed are used
    let written: usize = disk.data.lock().len();
    assert!(written < length as usize * 5 / 2, "{written} after {length}");
    for (number, seed) in numbers.iter().chain(&more) {
        assert_eq!(*store.read(*number).unwrap(), bytes(*seed));
    }
}

#[test]
fn wrong_bytes_are_never_used() {
    let (store, disk) = store(u32::MAX);
    let numbers = add(&store, 0..100);
    let sources = numbers.iter().map(|(_, seed)| SourceHash::of(&[&seed.to_le_bytes()])).collect::<Vec<_>>();
    numbers.iter().zip(&sources).for_each(|((number, _), source)| store.table.lock().set_source(*number, *source));
    store.sweep();
    let length = disk.data.lock().len();
    disk.data.lock()[length / 2] ^= 1;
    let lost: Vec<_> = numbers.iter().filter(|(number, _)| store.read(*number).is_none()).collect();
    let &[&(number, seed)] = &*lost else { panic!("{} are lost", lost.len()) };
    // It isn't tried again, and nobody else gets it
    let reads = disk.reads.load(Ordering::Relaxed);
    assert!(store.read(number).is_none());
    assert_eq!(disk.reads.load(Ordering::Relaxed), reads);
    assert_eq!(store.table.lock().share_source(sources[seed as usize]), None);
    // Until somebody has the right ones. Then all owners get them.
    assert_eq!(store.add(&bytes(seed)), number);
    assert_eq!(*store.read(number).unwrap(), bytes(seed));
    // Such a disk isn't trusted anymore
    let writes = disk.writes.load(Ordering::Relaxed);
    add(&store, 100..200);
    store.sweep();
    assert_eq!(disk.writes.load(Ordering::Relaxed), writes);
}

#[test]
fn a_disk_that_can_not_be_read_loses_only_what_is_asked_for() {
    let (store, disk) = store(u32::MAX);
    let numbers = add(&store, 0..100);
    store.sweep();
    let is_loaded = |number: u32| matches!(store.table.lock().read(number), Found::Loaded(_));
    let (in_memory, in_file): (Vec<_>, Vec<_>) = numbers.iter().partition(|(number, _)| is_loaded(*number));
    disk.fails_to_read.store(true, Ordering::Relaxed);
    let (number, _) = in_file[0];
    assert!(store.read(number).is_none());
    assert!(in_memory.iter().all(|(number, seed)| *store.read(*number).unwrap() == bytes(*seed)));
    disk.fails_to_read.store(false, Ordering::Relaxed);
    assert!(in_file[1..].iter().all(|(number, seed)| *store.read(*number).unwrap() == bytes(*seed)));
}

#[test]
fn the_file_gets_smaller_when_players_leave() {
    let (store, disk) = store(u32::MAX);
    let numbers = add(&store, 0..4000);
    store.sweep();
    let full = disk.data.lock().len();
    assert!(full > 8_000_000);
    for (number, _) in &numbers[100..] {
        store.remove_owner(*number);
    }
    assert!(store.table.lock().has_work());
    store.sweep();
    assert!(disk.data.lock().len() < full / 4);
    assert!(numbers[..100].iter().all(|(number, seed)| *store.read(*number).unwrap() == bytes(*seed)));
}

/// One worker thread for all players, and a disk that doesn't answer until the test wants it to
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn nobody_else_waits_for_a_slow_disk() {
    const TURNS: usize = 20;
    const PATIENCE: Duration = Duration::from_secs(60);
    let (store, disk) = store(u32::MAX);
    let numbers = add(&store, 0..200);
    store.sweep();
    let is_loaded = |number: u32| matches!(store.table.lock().read(number), Found::Loaded(_));
    let slow: Vec<_> = numbers.iter().copied().filter(|(number, _)| !is_loaded(*number)).take(3).collect();
    let fast = *numbers.iter().find(|(number, _)| is_loaded(*number)).unwrap();
    let store = Arc::new(store);

    // Two players read the same chunk, and two others each another one
    disk.is_stuck.store(true, Ordering::Release);
    let readers: Vec<_> = [slow[0], slow[0], slow[1], slow[2]]
        .map(|(number, seed)| {
            let store = store.clone();
            tokio::spawn(async move { assert_eq!(*store.read(number).unwrap(), bytes(seed)) })
        })
        .into();
    // Nobody waits for the read of somebody else to begin their own, and everybody else goes on and can use what is
    // in memory
    let others = tokio::spawn({
        let (store, disk) = (store.clone(), disk.clone());
        async move {
            while disk.waiting.lock().len() < slow.len() {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            for _ in 0..TURNS {
                tokio::time::sleep(Duration::from_millis(1)).await;
                assert_eq!(*store.read(fast.0).unwrap(), bytes(fast.1));
            }
        }
    });
    // A timeout of the runtime would never come, as the blocked worker is the one that looks at the clock
    let started = Instant::now();
    while !others.is_finished() && started.elapsed() < PATIENCE {
        std::thread::sleep(Duration::from_millis(1));
    }
    let went_on = others.is_finished();
    let is_somebody_done = readers.iter().any(tokio::task::JoinHandle::is_finished);
    // Before anything can fail, as the runtime waits for all threads at its end
    disk.is_stuck.store(false, Ordering::Release);
    assert!(went_on, "somebody waits for the disk of another player");
    assert!(!is_somebody_done);
    others.await.unwrap();
    for reader in readers {
        reader.await.unwrap();
    }
}

/// Players come and go in some threads, while another one writes to a real file
#[test]
fn many_threads_use_the_file_at_once() {
    let store = Arc::new(ByteStore::default());
    let folder = tempfile::tempdir().unwrap();
    let (file, _) = disk::open(&[folder.path().to_owned()]).unwrap();
    let (file, woken) = ByteFile::new(BUDGET, Box::new(file));
    assert!(store.use_file(file, u32::MAX));
    let weak = Arc::downgrade(&store);
    let sweeping = std::thread::spawn(move || {
        let mut sweeps = 0;
        while woken.recv().is_ok() {
            let Some(store) = weak.upgrade() else { break };
            store.sweep();
            sweeps += 1;
        }
        sweeps
    });
    std::thread::scope(|scope| {
        for thread in 0..4 {
            let store = &store;
            scope.spawn(move || {
                let mut random = StdRng::seed_from_u64(thread);
                let mut owned = Vec::new();
                for _ in 0..6000 {
                    if owned.len() < 150 {
                        // Often the same as in another thread
                        let seed = random.gen_range(0..600);
                        owned.push((store.add(&bytes(seed)), seed));
                    } else {
                        let (number, _) = owned.swap_remove(random.gen_range(0..owned.len()));
                        store.remove_owner(number);
                    }
                    let (number, seed) = owned[random.gen_range(0..owned.len())];
                    assert_eq!(*store.read(number).unwrap(), bytes(seed));
                }
                owned.into_iter().for_each(|(number, _)| store.remove_owner(number));
            });
        }
    });
    assert!(!store.file.get().unwrap().has_failed());
    // The other thread may still have its last batch
    let started = Instant::now();
    while loaded(&store) > 0 && started.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(store.table.lock().numbers(), 0);
    drop(store);
    assert!(sweeping.join().unwrap() > 0);
}

#[test]
fn the_same_bytes_have_the_same_number() {
    let one = StoredBytes::new(b"the same bytes");
    let other = StoredBytes::new(b"the same bytes");
    assert_eq!(one, other);
    assert_ne!(one, StoredBytes::new(b"other bytes"));
    drop(one);
    assert_eq!(&*other.read().unwrap(), b"the same bytes");
    assert_eq!(other.clone(), other);
    assert_eq!(size_of::<StoredBytes>(), 4);
}

#[test]
fn bytes_are_found_by_their_source_until_the_last_owner_is_gone() {
    let source = SourceHash::of(&[b"a source", b"of two parts"]);
    assert_ne!(source, SourceHash::of(&[b"a source"]));
    assert_eq!(StoredBytes::from_source(source), None);
    let bytes = StoredBytes::new(b"bytes with a source");
    bytes.set_source(source);
    assert_eq!(StoredBytes::from_source(source).as_ref(), Some(&bytes));
    drop(bytes);
    assert_eq!(StoredBytes::from_source(source), None);
}

/// How long a real disk needs, for example in a container:
/// `cargo test --release -p geyserite-core --lib cold_reads -- --ignored --nocapture`.
/// `TMPDIR` chooses the disk.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "measures the disk"]
fn cold_reads() {
    use std::os::fd::AsRawFd;

    let (file, place) = disk::open(&[std::env::temp_dir()]).unwrap();
    let descriptor = file.as_raw_fd();
    let store = ByteStore::default();
    assert!(store.use_file(ByteFile::new(BUDGET, Box::new(file)).0, u32::MAX));
    let numbers = add(&store, 0..30_000);
    let started = Instant::now();
    store.sweep();
    println!("{} bytes written to {place} in {:?}", store.table.lock().file_length(), started.elapsed());
    for is_cold in [false, true] {
        if is_cold {
            // SAFETY: the store has the file until the end of the test
            assert_eq!(unsafe { libc::posix_fadvise(descriptor, 0, 0, libc::POSIX_FADV_DONTNEED) }, 0);
        }
        let mut random = StdRng::seed_from_u64(is_cold.into());
        let mut times: Vec<_> = (0..1000)
            .map(|_| {
                let (number, seed) = numbers[random.gen_range(0..numbers.len())];
                let started = Instant::now();
                let read = store.read(number).unwrap();
                let time = started.elapsed();
                assert_eq!(*read, bytes(seed));
                time
            })
            .collect();
        times.sort_unstable();
        println!(
            "cold: {is_cold}, median {:?}, 90 % {:?}, 99 % {:?}, slowest {:?}",
            times[500], times[900], times[990], times[999]
        );
    }
}

#[test]
fn the_file_can_get_a_size() {
    const LIMIT: u64 = 64 << 20;
    let maximum = |setting| maximum_length(setting, LIMIT);
    assert_eq!(
        [None, Some("true"), Some("nonsense"), Some("1g"), Some("9g")].map(maximum),
        [256 << 20, 256 << 20, 256 << 20, 1 << 30, u32::MAX]
    );
}

#[test]
fn sizes_tell_whose_bytes_are_where() {
    let (store, _) = store(u32::MAX);
    let numbers: Vec<_> = add(&store, 0..6).into_iter().map(|(number, _)| number).collect();
    let length = |seed: u64| bytes(seed).len();
    // Two have the first one, but it is only there once
    assert_eq!(store.add(&bytes(0)), numbers[0]);
    let file = store.file.get().unwrap();
    [1, 2, 4].iter().for_each(|index: &usize| file.move_one(&store.table, numbers[*index]));
    store.table.lock().lose(numbers[2]);
    store.remove_owner(numbers[5]);

    let chunks = [0, 1, 2].map(|index| numbers[index]).into();
    let [of_chunks, others] = store.table.lock().sizes(&chunks);
    assert_eq!(of_chunks, Sizes { in_memory: length(0), in_file: length(1) });
    assert_eq!(others, Sizes { in_memory: length(3), in_file: length(4) });
}
