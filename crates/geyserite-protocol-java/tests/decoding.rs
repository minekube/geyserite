//! Whatever somebody sends: reading it never panics, never takes much memory and never takes long
//!
//! `GEYSERITE_FUZZ_ROUNDS` says how many inputs each packet gets, `GEYSERITE_FUZZ_SEED` which ones.

#![expect(clippy::print_stderr, clippy::unwrap_used, reason = "it is a test")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::LazyLock;
use std::thread;
use std::time::{Duration, Instant};

use bedrock_protocol_rs::codec::{codecs, PacketRecipient};
use bytes::{Buf, Bytes, BytesMut};
use geyserite_protocol_java::data::DataComponentType;
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::nesting::MAX_NESTING;
use geyserite_protocol_java::packets::clientbound::ClientboundSetCursorItemPacket;
use geyserite_protocol_java::{MinecraftPacket, ProtocolState};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// Measures how much memory a thread takes at once
struct Measuring;

thread_local! {
    static USED: Cell<isize> = const { Cell::new(0) };
    static MOST: Cell<isize> = const { Cell::new(0) };
}

fn count(change: isize) {
    USED.set(USED.get() + change);
    MOST.set(MOST.get().max(USED.get()));
}

// SAFETY: everything is done by the allocator of the system
unsafe impl GlobalAlloc for Measuring {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // Ends only this test, before it takes all the memory of the machine
        if USED.get() + layout.size() as isize > NEVER_MORE {
            return std::ptr::null_mut();
        }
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

/// What one thread may take before the test is aborted
const NEVER_MORE: isize = 512 * 1024 * 1024;

#[global_allocator]
static MEMORY: Measuring = Measuring;

/// The biggest input. Real packets can be bigger, but what is wrong shows with small ones.
const MAX_INPUT: usize = 2048;
/// What an input of that size may take
const MAX_MEMORY: isize = 4 * 1024 * 1024;
const MAX_TIME: Duration = Duration::from_millis(500);

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(default)
}

/// Bytes that say something in most formats: small numbers, NBT types, and the ends of numbers
fn byte(random: &mut StdRng) -> u8 {
    match random.gen_range(0..10) {
        0..=2 => random.gen_range(0..3),
        3..=5 => random.gen_range(0..16),
        6 => *[0x7F, 0x80, 0x81, 0xFE, 0xFF].get(random.gen_range(0..5)).unwrap(),
        7 => random.gen_range(b'a'..=b'z'),
        _ => random.gen(),
    }
}

/// Many of them, as making each one when it is needed takes longer than everything that is tested
static BYTES: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let mut random = StdRng::seed_from_u64(setting("GEYSERITE_FUZZ_SEED", 1));
    (0..256 * 1024).map(|_| byte(&mut random)).collect()
});

fn bytes(random: &mut StdRng, most: usize) -> &'static [u8] {
    let length = random.gen_range(0..=most);
    let start = random.gen_range(0..=BYTES.len() - length);
    &BYTES[start..start + length]
}

/// How large a packet gets by repeating a part of it, and what it may take then. Our packets of Java servers may need
/// 16 MiB, see `MAX_PACKET_MEMORY`.
const REPEATED: usize = 1024 * 1024;
const MAX_REPEATED_MEMORY: isize = 24 * 1024 * 1024;

/// Finds what contains itself, whatever it is: some part of a packet that is repeated thousands of times is another
/// level each time, or one more entry of a list. Runs with the stack of the threads that handle packets, so whatever
/// goes too deep aborts the test.
fn repeat(name: &str, starts: &[Vec<u8>], decode: impl Fn(&mut Bytes) + Send) -> Vec<String> {
    let run = move || {
        let mut problems = Vec::new();
        let mut random = StdRng::seed_from_u64(setting("GEYSERITE_FUZZ_SEED", 1));
        for _ in 0..setting("GEYSERITE_FUZZ_ROUNDS", 300) / 3 {
            let start = &starts[random.gen_range(0..starts.len())];
            if start.len() < 2 {
                continue;
            }
            let from = random.gen_range(0..start.len() - 1);
            let to = random.gen_range(from + 1..=start.len().min(from + 24));
            let mut input = start[..from].to_vec();
            // The length of a list can be in front of it
            if from > 0 && random.gen() {
                input.truncate(from - 1);
                input.extend([0xFF, 0xFF, 0x3F]);
            }
            input.extend(start[from..to].repeat(REPEATED / (to - from)));
            input.extend(&start[to..]);

            let mut input = Bytes::from(input);
            let (before, started) = (USED.get(), Instant::now());
            MOST.set(before);
            let failed = catch_unwind(AssertUnwindSafe(|| decode(&mut input))).is_err();
            let (memory, time) = (MOST.get() - before, started.elapsed());
            let what = if failed {
                "panicked".to_owned()
            } else if memory > MAX_REPEATED_MEMORY {
                format!("took {memory} bytes")
            } else if time > MAX_TIME * 4 {
                format!("took {time:?}")
            } else {
                continue;
            };
            problems.push(format!(
                "{name} {what}: {:02x?} and then {:02x?} repeated",
                &start[..from],
                &start[from..to]
            ));
            if problems.len() == 3 {
                break;
            }
        }
        problems
    };
    thread::scope(|scope| {
        thread::Builder::new().stack_size(2 * 1024 * 1024).spawn_scoped(scope, run).unwrap().join().unwrap()
    })
}

/// Reads many inputs. Those that were read the furthest are the start of the next ones, and are returned with the
/// problems.
fn fuzz(name: &str, decode: impl Fn(&mut Bytes)) -> (Vec<String>, Vec<Vec<u8>>) {
    // If the test is aborted, this tells by what
    eprintln!("{name}");
    let mut problems = Vec::new();
    let mut random = StdRng::seed_from_u64(setting("GEYSERITE_FUZZ_SEED", 1));
    let mut starts: Vec<Vec<u8>> = vec![Vec::new()];
    for _ in 0..setting("GEYSERITE_FUZZ_ROUNDS", 300) {
        let mut input = starts[random.gen_range(0..starts.len())].clone();
        for _ in 0..random.gen_range(0..3) {
            if let Some(index) = (!input.is_empty()).then(|| random.gen_range(0..input.len())) {
                input[index] = byte(&mut random);
            }
        }
        let more = if random.gen_ratio(1, 8) { MAX_INPUT } else { 64 };
        input.extend_from_slice(bytes(&mut random, more));
        input.truncate(MAX_INPUT);

        let mut rest = Bytes::from(input.clone());
        let started = Instant::now();
        MOST.set(USED.get());
        let before = USED.get();
        let result = catch_unwind(AssertUnwindSafe(|| decode(&mut rest)));
        let (memory, time) = (MOST.get() - before, started.elapsed());
        let problem = if result.is_err() {
            "panicked".to_owned()
        } else if memory > MAX_MEMORY {
            format!("took {memory} bytes")
        } else if time > MAX_TIME {
            format!("took {time:?}")
        } else {
            let read = input.len() - rest.len();
            if read > starts.last().map_or(0, Vec::len) {
                starts.push(input[..read].to_vec());
                if starts.len() > 32 {
                    starts.remove(0);
                }
            }
            continue;
        };
        problems.push(format!("{name} {problem}: {:02x?}", &input[..input.len().min(80)]));
        if problems.len() == 3 {
            break;
        }
    }
    (problems, starts)
}

/// Finds the problems of each item, with all the processors there are
fn in_threads<T: Sync>(items: &[T], problems_of: impl Fn(&T) -> Vec<String> + Sync) -> Vec<String> {
    let next = AtomicUsize::new(0);
    let work = || {
        let items = std::iter::from_fn(|| items.get(next.fetch_add(1, Ordering::Relaxed)));
        items.flat_map(&problems_of).collect::<Vec<_>>()
    };
    thread::scope(|scope| {
        let threads = thread::available_parallelism().map_or(1, usize::from);
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        threads.into_iter().flat_map(|thread| thread.join().unwrap()).collect()
    })
}

#[test]
fn packets_of_bedrock_clients() {
    let problems = in_threads(&codecs().collect::<Vec<_>>(), |codec| {
        let mut problems = Vec::new();
        for definition in codec.definitions() {
            let name = format!("{} {}", codec.protocol_version, definition.name);
            let read = |input: &mut Bytes| {
                if let Ok(packet) = codec.try_decode(input, definition.id) {
                    // What can be read can be written
                    let _ = codec.try_encode(&mut BytesMut::new(), packet.as_ref());
                }
            };
            let (found, starts) = fuzz(&name, read);
            problems.extend(found);
            // We only read what clients send
            if definition.recipient != PacketRecipient::Client {
                problems.extend(repeat(&name, &starts, read));
            }
        }
        problems
    });
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Chance alone finds no items in items
#[test]
fn items_in_items_of_java_servers() {
    // Up to the value of its only component: count, item, one added and no removed component
    let item = |kind: DataComponentType, before: &[u8]| [&[1, 1, 1, 0, kind as u8][..], before].concat();
    let around = [
        item(DataComponentType::UseRemainder, &[]),
        item(DataComponentType::BundleContents, &[1]),
        item(DataComponentType::Container, &[1, 1]),
    ];
    let mut problems = Vec::new();
    for around in around {
        for depth in [1, MAX_NESTING / 2, MAX_NESTING, 10 * MAX_NESTING] {
            let items = around.repeat(depth);
            let (found, _) = fuzz(&format!("{depth} times {around:?}"), |input| {
                let mut packet = Bytes::from([&items, &input[..]].concat());
                let _ = ClientboundSetCursorItemPacket::deserialize(&mut packet);
                input.advance(input.len().saturating_sub(packet.len()));
            });
            problems.extend(found);
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn packets_of_java_servers() {
    let mut problems = Vec::new();
    for state in [ProtocolState::Status, ProtocolState::Login, ProtocolState::Configuration, ProtocolState::Game] {
        let registry = MINECRAFT_CODEC.get_registry(state).unwrap();
        for definition in (0..).map_while(|id| registry.get_clientbound_definition(id)) {
            let read = |input: &mut Bytes| _ = definition.new_instance(input);
            let (found, starts) = fuzz(definition.name(), read);
            problems.extend(found);
            problems.extend(repeat(definition.name(), &starts, read));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
