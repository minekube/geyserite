//! What a peer can make this side hold, measured on the heap instead of with the counters, which
//! repeats, replacements and overlaps could trick

#![expect(clippy::print_stdout, reason = "it is a test")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::net::{IpAddr, Ipv4Addr};

use bytes::{BufMut, Bytes, BytesMut};
use rak_rs::Session;

struct Counting;

thread_local! {
    static USED: Cell<isize> = const { Cell::new(0) };
}

// SAFETY: the allocator of the system does all of it, this only counts
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        USED.set(USED.get() + layout.size() as isize);
        // Ends only this test, before it takes all the memory of the machine
        if USED.get() > 512 * 1024 * 1024 {
            return std::ptr::null_mut();
        }
        // SAFETY: the caller keeps to the same rules
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        USED.set(USED.get() - layout.size() as isize);
        // SAFETY: the caller keeps to the same rules
        unsafe { System.dealloc(memory, layout) }
    }
}

#[global_allocator]
static HEAP: Counting = Counting;

/// Split and out-of-order messages may have 8 MiB each, and the bookkeeping comes on top
const MOST: isize = 24 * 1024 * 1024;
/// The biggest datagram a listener takes
const DATAGRAM: usize = 2048;
/// The size of a frame is told in bits, with 16 of them
const MOST_OF_A_FRAME: usize = 8191;
/// As many as one address may send within a tick
const DATAGRAMS_A_TICK: u32 = 120;

const UNRELIABLE: u8 = 0;
const RELIABLE: u8 = 2;
const RELIABLE_ORDERED: u8 = 3;

fn u24(out: &mut BytesMut, value: u32) {
    out.put_uint_le(value.into(), 3);
}

struct Frame {
    reliability: u8,
    reliable: u32,
    ordered: u32,
    /// Count, id and index
    part: Option<(u32, u16, u32)>,
    size: usize,
}

const PLAIN: Frame = Frame { reliability: UNRELIABLE, reliable: 0, ordered: 0, part: None, size: 1 };

/// One datagram as the wire has it. What is left of its size are messages that are delivered at once.
fn datagram(index: u32, size: usize, frames: &[Frame]) -> Bytes {
    let mut out = BytesMut::with_capacity(size);
    out.put_u8(0x84);
    u24(&mut out, index);
    let mut write = |frame: &Frame, size: usize| {
        out.put_u8(frame.reliability << 5 | if frame.part.is_some() { 0x10 } else { 0 });
        out.put_u16((size * 8) as u16);
        if matches!(frame.reliability, RELIABLE | RELIABLE_ORDERED) {
            u24(&mut out, frame.reliable);
        }
        if frame.reliability == RELIABLE_ORDERED {
            u24(&mut out, frame.ordered);
            out.put_u8(0);
        }
        if let Some((count, id, index)) = frame.part {
            out.put_u32(count);
            out.put_u16(id);
            out.put_u32(index);
        }
        out.put_bytes(0xfe, size);
        out.len()
    };
    let mut used = frames.iter().map(|frame| write(frame, frame.size)).last().unwrap_or(4);
    while used + 4 < size {
        used = write(&PLAIN, (size - used - 3).min(MOST_OF_A_FRAME));
    }
    out.freeze()
}

/// Lets a peer send until the session ends or it had its time, and returns the most that was held
fn attack(mut next: impl FnMut(u32) -> Bytes) -> isize {
    let mut session = Session::new(1400, IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    let before = USED.get();
    let (mut most, mut received) = (0, 0);
    for index in 0..60_000 {
        let datagram = next(index);
        if session.closed().is_some() || session.receive(i64::from(index / DATAGRAMS_A_TICK) * 10, datagram).is_err() {
            break;
        }
        received += 1;
        while session.poll_message().is_some() {}
        if index % DATAGRAMS_A_TICK == 0 {
            session.tick(i64::from(index / DATAGRAMS_A_TICK) * 10);
            while session.poll_transmit().is_some() {}
        }
        most = most.max(USED.get() - before);
    }
    // Or a datagram that nobody understands would look harmless
    assert!(received > 100, "the session took only {received} datagrams");
    most
}

fn assert_little(what: &str, most: isize) {
    println!("{what}: {} KB", most / 1000);
    assert!(most < MOST, "{what}: {most} bytes");
}

#[test]
fn messages_out_of_order() {
    // The first one never comes. Each is tiny, but came in a big datagram.
    let ordered = |ordered: fn(u32) -> u32, size| {
        move |index| {
            let frame =
                Frame { reliability: RELIABLE_ORDERED, reliable: index, ordered: ordered(index), size, ..PLAIN };
            datagram(index, DATAGRAM, &[frame])
        }
    };
    assert_little("different ones", attack(ordered(|index| index % 30_000 + 1, 1)));
    assert_little("the same one again", attack(ordered(|_| 1, 1)));
    assert_little("the same big one again", attack(ordered(|_| 1, 1900)));
    assert_little("two in turns", attack(ordered(|index| index % 2 + 1, 1900)));
}

#[test]
fn parts_of_messages() {
    let part = |part: fn(u32) -> (u32, u16, u32), size| {
        move |index| {
            let frame = Frame { reliability: RELIABLE, reliable: index, part: Some(part(index)), size, ..PLAIN };
            datagram(index, DATAGRAM, &[frame])
        }
    };
    assert_little("different ones", attack(part(|index| (8192, (index / 8000) as u16, index % 8000), 0)));
    assert_little("big ones", attack(part(|index| (8192, (index / 8000) as u16, index % 8000), 1900)));
    assert_little("the same one again", attack(part(|_| (8192, 1, 1), 1900)));
    assert_little("the same place in other messages", attack(part(|index| (8192, (index % 65_536) as u16, 1), 1900)));
    assert_little("the same message with another size", attack(part(|index| (2 + index % 8000, 1, 0), 1900)));
}

#[test]
fn reports_of_what_arrived_and_gaps() {
    let ranges = |kind: u8| {
        move |_| {
            // The same range as often as it fits, all of them overlapping
            let mut out = BytesMut::new();
            out.put_u8(0x80 | kind);
            out.put_u16(290);
            for start in 0..290 {
                out.put_u8(0);
                u24(&mut out, start);
                u24(&mut out, 0xff_ffff);
            }
            out.freeze()
        }
    };
    assert_little("received", attack(ranges(0x40)));
    assert_little("lost", attack(ranges(0x20)));
    assert_little("gaps between datagrams", attack(|index| datagram(index * 250, 40, &[PLAIN])));
    let gaps =
        |index| datagram(index, 40, &[Frame { reliability: RELIABLE, reliable: index % 30_000 * 2 + 1, ..PLAIN }]);
    assert_little("gaps between messages", attack(gaps));
}
