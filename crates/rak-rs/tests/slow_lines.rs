//! Sessions over slow, lossy and shared lines. Time and network are simulated, both ends are real sessions.

#![expect(clippy::unwrap_used, reason = "it is a test")]

use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr};

use bytes::Bytes;
use rak_rs::{DisconnectReason, Priority, Reliability, Session};

const MESSAGE: usize = 60_000;
/// What the proxy gives the transport before it waits
const MOST_QUEUED: usize = 128 * 1024;
const KB: f64 = 1000.0;

/// A line that takes one datagram after the other, from a buffer that drops what has no room
#[derive(Clone, Copy)]
struct Line {
    /// Bytes per second
    rate: fn(i64) -> f64,
    /// Milliseconds for one way
    way: fn(i64) -> i64,
    buffer: f64,
    /// How many get lost, to the client and back
    loss: (f64, f64),
    /// Up to so many milliseconds more
    jitter: f64,
    /// Bytes per second for each player, in 20 messages. As much as the line takes if 0.
    load: usize,
    /// From when until when the server stands still, in milliseconds
    stop: (i64, i64),
    /// From when until when everything gets lost, as for a phone that changes its network
    gap: (i64, i64),
    players: usize,
    /// Whether something else is downloaded over the same line, as TCP does it
    download: bool,
}

const LINE: Line = Line {
    rate: |_| 250.0 * KB,
    way: |_| 100,
    buffer: 64.0 * KB,
    loss: (0.0, 0.0),
    jitter: 0.0,
    load: 0,
    stop: (0, 0),
    gap: (0, 0),
    players: 1,
    download: false,
};

/// Far less than the line takes
const GAME: Line = Line { rate: |_| 1000.0 * KB, load: 30_000, ..LINE };

struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn send(server: &mut Session, now: i64, size: usize) {
    let mut message = vec![7; size];
    message[0] = 0xfe;
    server.send(now, message.into(), Reliability::ReliableOrdered, Priority::Normal).unwrap();
}

/// How it went after the first sixth of the time
#[derive(Debug, Default, Clone)]
struct Outcome {
    /// KB/s that each player got as messages
    speeds: Vec<f64>,
    /// KB/s that went into the line
    sent: f64,
    /// Milliseconds that half of the datagrams, and 95 of 100, waited in the buffer
    waited: (f64, f64),
    /// The longest time without a message, in seconds
    longest_pause: f64,
    /// KB/s of the other download
    download: f64,
    ended: Vec<DisconnectReason>,
}

struct Player {
    server: Session,
    client: Session,
    received: usize,
    last: i64,
}

/// Another download: grows by a packet per round trip, and goes back to 7 / 10 if one is lost
struct Download {
    window: f64,
    in_flight: f64,
    is_starting: bool,
    next: u32,
    expected: u32,
    recovers_until: u32,
    acknowledged: usize,
    last: i64,
}

enum Packet {
    Of(usize, Bytes),
    Download(u32),
}

const PACKET: f64 = 1400.0;

fn run(line: Line, seconds: i64, seed: u64) -> Outcome {
    let mut random = Random(seed * 7919 + 12345);
    for _ in 0..20 {
        random.next();
    }
    let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let session = || Session::new(1400, ip, 0);
    let player = || Player { server: session(), client: session(), received: 0, last: 0 };
    let mut players: Vec<_> = (0..line.players).map(|_| player()).collect();
    let mut other = Download {
        window: 10.0,
        in_flight: 0.0,
        is_starting: true,
        next: 0,
        expected: 0,
        recovers_until: 0,
        acknowledged: 0,
        last: 0,
    };
    let (mut down, mut up) = (VecDeque::new(), VecDeque::new());
    let (mut last_down, mut last_up, mut free_at) = (0, 0, 0f64);
    let (mut waited, mut sent, mut outcome) = (Vec::new(), 0f64, Outcome::default());
    let (from, end) = (seconds * 1000 / 6, seconds * 1000);
    for now in 0..end {
        while down.front().is_some_and(|(at, _)| *at <= now) {
            match down.pop_front().unwrap().1 {
                Packet::Of(player, datagram) => players[player].client.receive(now, datagram).unwrap(),
                download @ Packet::Download(_) => up.push_back((now + (line.way)(now), download)),
            }
        }
        let stands_still = (line.stop.0..line.stop.1).contains(&now);
        let is_gone = (line.gap.0..line.gap.1).contains(&now);
        while !stands_still && up.front().is_some_and(|(at, _)| *at <= now) {
            match up.pop_front().unwrap().1 {
                Packet::Of(player, datagram) => players[player].server.receive(now, datagram).unwrap(),
                // Nobody waits anymore for what comes later than the next
                Packet::Download(index) if index < other.expected => {}
                Packet::Download(index) => {
                    other.in_flight -= f64::from(index + 1 - other.expected);
                    if index > other.expected && index >= other.recovers_until {
                        (other.window, other.is_starting) = ((other.window * 0.7).max(2.0), false);
                        other.recovers_until = other.next;
                    }
                    other.window += if other.is_starting { 1.0 } else { 1.0 / other.window };
                    (other.expected, other.last) = (index + 1, now);
                    other.acknowledged += usize::from(now > from);
                }
            }
        }
        let mut leaving = Vec::new();
        for (index, player) in players.iter_mut().enumerate() {
            while line.load == 0 && player.server.queued_bytes() < MOST_QUEUED && player.server.closed().is_none() {
                send(&mut player.server, now, MESSAGE);
            }
            if line.load > 0 && now % 50 == 0 && !stands_still && player.server.closed().is_none() {
                send(&mut player.server, now, line.load / 20);
            }
            // Never at the same time
            if (now + index as i64) % 10 == 0 && !stands_still {
                player.server.tick(now);
            }
            if (now + index as i64) % 10 == 5 {
                player.client.tick(now);
            }
            leaving.extend(
                std::iter::from_fn(|| player.server.poll_transmit()).map(|datagram| Packet::Of(index, datagram)),
            );
            for datagram in std::iter::from_fn(|| player.client.poll_transmit()) {
                if random.next() >= line.loss.1 && !is_gone {
                    last_up = last_up.max(now + (line.way)(now) + (random.next() * line.jitter) as i64);
                    up.push_back((last_up, Packet::Of(index, datagram)));
                }
            }
            for message in std::iter::from_fn(|| player.client.poll_message()) {
                if now > from {
                    player.received += message.len();
                    outcome.longest_pause = outcome.longest_pause.max((now - player.last.max(from)) as f64 / 1000.0);
                }
                player.last = now;
            }
        }
        if now - other.last > 1000 + 2 * (line.buffer / (line.rate)(now) * 1000.0) as i64 {
            // Everything that was on its way is lost
            (other.in_flight, other.window, other.expected, other.last) = (0.0, 2.0, other.next, now);
        }
        while line.download && now >= 2000 && other.in_flight < other.window {
            leaving.push(Packet::Download(other.next));
            other.next += 1;
            other.in_flight += 1.0;
        }
        let rate = (line.rate)(now) / 1000.0;
        for packet in leaving {
            let size = if let Packet::Of(_, datagram) = &packet { datagram.len() as f64 + 28.0 } else { PACKET };
            let waits = (free_at - now as f64).max(0.0);
            if now > from && matches!(packet, Packet::Of(..)) {
                sent += size;
                waited.push(waits);
            }
            if waits * rate + size > line.buffer {
                continue;
            }
            free_at = free_at.max(now as f64) + size / rate;
            if random.next() >= line.loss.0 && !is_gone {
                last_down =
                    last_down.max(free_at.ceil() as i64 + (line.way)(now) + (random.next() * line.jitter) as i64);
                down.push_back((last_down, packet));
            }
        }
    }
    let time = (end - from) as f64;
    for player in &players {
        outcome.speeds.push(player.received as f64 / time);
        outcome.longest_pause = outcome.longest_pause.max((end - player.last.max(from)) as f64 / 1000.0);
        outcome.ended.extend([player.server.closed(), player.client.closed()].into_iter().flatten());
    }
    waited.sort_by(f64::total_cmp);
    let at = |part: f64| waited.get((waited.len() as f64 * part) as usize).copied().unwrap_or_default();
    outcome.waited = (at(0.5), at(0.95));
    outcome.sent = sent / time;
    outcome.download = other.acknowledged as f64 * PACKET / time;
    outcome
}

const LINES: &[(&str, Line)] = &[
    ("1 % loss", Line { loss: (0.01, 0.01), ..LINE }),
    ("3 % loss", Line { loss: (0.03, 0.03), ..LINE }),
    ("no loss", LINE),
    ("1 % loss, jitter 60 ms", Line { loss: (0.01, 0.01), jitter: 60.0, ..LINE }),
    ("1 MB/s, 100 ms, 0.2 %", Line { rate: |_| 1000.0 * KB, way: |_| 50, loss: (0.002, 0.002), ..LINE }),
    (
        "1 MB/s, 80 ms, 0.2 %, jitter 60 ms",
        Line { rate: |_| 1000.0 * KB, way: |_| 40, loss: (0.002, 0.002), jitter: 60.0, ..LINE },
    ),
    ("30 KB/s, 1 %", Line { rate: |_| 30.0 * KB, loss: (0.01, 0.01), ..LINE }),
    ("20 KB/s, no loss", Line { rate: |_| 20.0 * KB, ..LINE }),
    ("250 KB/s, buffer 512 KB", Line { buffer: 512.0 * KB, ..LINE }),
    ("250 KB/s, 40 ms, buffer 1 MB", Line { way: |_| 20, buffer: 1000.0 * KB, ..LINE }),
    ("60 KB/s, 100 ms, buffer 256 KB", Line { rate: |_| 60.0 * KB, way: |_| 50, buffer: 256.0 * KB, ..LINE }),
    ("100 KB/s, 100 ms, buffer 1 MB", Line { rate: |_| 100.0 * KB, way: |_| 50, buffer: 1000.0 * KB, ..LINE }),
    ("20 KB/s, 100 ms, buffer 256 KB", Line { rate: |_| 20.0 * KB, way: |_| 50, buffer: 256.0 * KB, ..LINE }),
    (
        "500, then 50 KB/s, 100 ms, 1 %",
        Line { rate: |now| if now > 30_000 { 50.0 * KB } else { 500.0 * KB }, way: |_| 50, loss: (0.01, 0.01), ..LINE },
    ),
    (
        "500, then 50 KB/s, buffer 512 KB",
        Line { rate: |now| if now > 30_000 { 50.0 * KB } else { 500.0 * KB }, way: |_| 50, buffer: 512.0 * KB, ..LINE },
    ),
    (
        "50, then 500 KB/s, 100 ms, 1 %",
        Line { rate: |now| if now > 30_000 { 500.0 * KB } else { 50.0 * KB }, way: |_| 50, loss: (0.01, 0.01), ..LINE },
    ),
    (
        "5 MB/s, then 100 KB/s, buffer 256 KB",
        Line {
            rate: |now| if now > 15_000 { 100.0 * KB } else { 5000.0 * KB },
            way: |_| 10,
            buffer: 256.0 * KB,
            jitter: 10.0,
            loss: (0.002, 0.002),
            ..LINE
        },
    ),
    (
        "5 MB/s, then 100 KB/s, buffer 512 KB",
        Line {
            rate: |now| if now > 15_000 { 100.0 * KB } else { 5000.0 * KB },
            way: |_| 10,
            buffer: 512.0 * KB,
            jitter: 10.0,
            loss: (0.002, 0.002),
            ..LINE
        },
    ),
    (
        "2 MB/s, then 50 KB/s, buffer 128 KB",
        Line {
            rate: |now| if now > 15_000 { 50.0 * KB } else { 2000.0 * KB },
            way: |_| 10,
            buffer: 128.0 * KB,
            jitter: 10.0,
            loss: (0.002, 0.002),
            ..LINE
        },
    ),
    (
        "5 MB/s, then 20 KB/s, buffer 33 KB",
        Line { rate: |now| if now > 15_000 { 20.0 * KB } else { 5000.0 * KB }, way: |_| 5, buffer: 33.0 * KB, ..LINE },
    ),
    (
        "10 ms, then 1 s, 5 MB/s, buffer 512 KB",
        Line { rate: |_| 5000.0 * KB, way: |now| if now > 30_000 { 500 } else { 5 }, buffer: 512.0 * KB, ..LINE },
    ),
    ("40, then 200 ms, 1 %", Line { way: |now| if now > 30_000 { 100 } else { 20 }, loss: (0.01, 0.01), ..LINE }),
    ("game, 20 ms", Line { way: |_| 10, ..GAME }),
    ("game, 20, then 80 ms", Line { way: |now| if now > 10_000 { 40 } else { 10 }, ..GAME }),
    ("game, 20, then 150 ms", Line { way: |now| if now > 10_000 { 75 } else { 10 }, ..GAME }),
    ("game, 20, then 300 ms", Line { way: |now| if now > 10_000 { 150 } else { 10 }, ..GAME }),
    ("game, 20, then 1000 ms", Line { way: |now| if now > 10_000 { 500 } else { 10 }, ..GAME }),
    ("game, 20, then 3000 ms", Line { way: |now| if now > 10_000 { 1500 } else { 10 }, ..GAME }),
    ("game, 20, then 80 ms, 1 %", Line { way: |now| if now > 10_000 { 40 } else { 10 }, loss: (0.01, 0.01), ..GAME }),
    ("game, 20 ms, the server stops for 2 s", Line { way: |_| 10, stop: (10_000, 12_000), ..GAME }),
    (
        "game, 20 ms, 2 s, then 300 ms",
        Line { way: |now| if now > 10_000 { 150 } else { 10 }, stop: (10_000, 12_000), ..GAME },
    ),
    (
        "game, 20 ms, nothing for 0.5 s, then 400 ms",
        Line { way: |now| if now > 10_000 { 200 } else { 10 }, gap: (10_000, 10_500), ..GAME },
    ),
    (
        "game, 20 ms, nothing for 0.5 s, then 600 ms",
        Line { way: |now| if now > 10_000 { 300 } else { 10 }, gap: (10_000, 10_500), ..GAME },
    ),
    (
        "game, 20 ms, nothing for 0.5 s, then 1000 ms",
        Line { way: |now| if now > 10_000 { 500 } else { 10 }, gap: (10_000, 10_500), ..GAME },
    ),
    (
        "game, 20 ms, nothing for 3 s, then 600 ms",
        Line { way: |now| if now > 10_000 { 300 } else { 10 }, gap: (10_000, 13_000), ..GAME },
    ),
    ("two players", Line { players: 2, ..LINE }),
    ("two players, 1 %", Line { players: 2, loss: (0.01, 0.01), ..LINE }),
    ("two players, 500 KB/s, buffer 512 KB", Line { rate: |_| 500.0 * KB, players: 2, buffer: 512.0 * KB, ..LINE }),
    ("with a download, 60 ms", Line { rate: |_| 1000.0 * KB, way: |_| 30, buffer: 64.0 * KB, download: true, ..LINE }),
    (
        "with a download, 60 ms, buffer 512 KB",
        Line { rate: |_| 1000.0 * KB, way: |_| 30, buffer: 512.0 * KB, download: true, ..LINE },
    ),
    ("good: 10 MB/s, 20 ms", Line { rate: |_| 10_000.0 * KB, way: |_| 10, buffer: 512.0 * KB, ..LINE }),
    ("good: 10 MB/s, 80 ms", Line { rate: |_| 10_000.0 * KB, way: |_| 40, buffer: 512.0 * KB, ..LINE }),
];

/// Runs these lines, all at the same time
fn outcomes(names: &[&str], seconds: i64) -> Vec<(&'static str, Outcome)> {
    let lines = names.iter().map(|wanted| LINES.iter().find(|(name, _)| name == wanted).expect("the name of a line"));
    let threads: Vec<_> =
        lines.map(|&(name, line)| (name, std::thread::spawn(move || run(line, seconds, 1)))).collect();
    threads.into_iter().map(|(name, thread)| (name, thread.join().unwrap())).collect()
}

/// It gets 30 KB/s. In Java nothing arrives anymore from 150 ms on, for good (also tried with real sockets).
#[test]
fn a_game_goes_on_when_its_round_trip_gets_longer() {
    let least = [
        ("game, 20, then 80 ms", 28.0),
        ("game, 20, then 150 ms", 28.0),
        ("game, 20, then 300 ms", 28.0),
        // As much as the window of Java allows
        ("game, 20, then 1000 ms", 8.0),
        ("game, 20, then 80 ms, 1 %", 28.0),
        ("game, 20 ms, the server stops for 2 s", 27.0),
        ("game, 20 ms, 2 s, then 300 ms", 27.0),
    ];
    for ((name, outcome), (_, least)) in outcomes(&least.map(|line| line.0), 40).into_iter().zip(least) {
        assert!(
            outcome.speeds[0] > least && outcome.longest_pause < 4.0 && outcome.ended.is_empty(),
            "{name}: {outcome:?}"
        );
    }
}

/// Whatever was sent in the gap never gets acknowledged, only what came after it. With less than all of the time in the
/// known indices, 0.1 KB/s arrive from then on. A long round trip only gets what the window of Java allows.
#[test]
fn a_game_goes_on_after_a_gap_and_with_a_longer_round_trip() {
    let least = [
        ("game, 20 ms, nothing for 0.5 s, then 400 ms", 24.0),
        ("game, 20 ms, nothing for 0.5 s, then 600 ms", 14.0),
        ("game, 20 ms, nothing for 0.5 s, then 1000 ms", 6.0),
        ("game, 20 ms, nothing for 3 s, then 600 ms", 12.0),
    ];
    for ((name, outcome), (_, least)) in outcomes(&least.map(|line| line.0), 40).into_iter().zip(least) {
        assert!(
            outcome.speeds[0] > least && outcome.longest_pause < 5.0 && outcome.ended.is_empty(),
            "{name}: {outcome:?}"
        );
    }
}

/// More than 2 seconds of datagrams fit into the buffer, so everything is sent again before it can be acknowledged
#[test]
fn no_line_stands_still_however_long_it_takes() {
    let lines = [
        "250 KB/s, buffer 512 KB",
        "250 KB/s, 40 ms, buffer 1 MB",
        "60 KB/s, 100 ms, buffer 256 KB",
        "100 KB/s, 100 ms, buffer 1 MB",
        "20 KB/s, no loss",
        "20 KB/s, 100 ms, buffer 256 KB",
        "30 KB/s, 1 %",
        "40, then 200 ms, 1 %",
        "5 MB/s, then 20 KB/s, buffer 33 KB",
    ];
    for (name, outcome) in outcomes(&lines, 40) {
        assert!(
            outcome.speeds[0] > 10.0 && outcome.longest_pause < 15.0 && outcome.ended.is_empty(),
            "{name}: {outcome:?}"
        );
    }
}

/// `cargo test -p rak-rs --release --test slow_lines -- --ignored --nocapture`
#[test]
#[ignore = "prints a table"]
fn how_fast_all_lines_are() {
    let threads: Vec<_> = LINES
        .iter()
        .map(|&(name, line)| {
            std::thread::spawn(move || {
                let outcomes: Vec<_> = (1..=8).map(|seed| run(line, 60, seed)).collect();
                let mean = |of: &dyn Fn(&Outcome) -> f64| outcomes.iter().map(of).sum::<f64>() / 8.0;
                let speeds = || outcomes.iter().flat_map(|outcome| &outcome.speeds).copied();
                let ended: usize = outcomes.iter().map(|outcome| outcome.ended.len()).sum();
                format!(
                    "{name:38} {:6.0} KB/s ({:.0} to {:.0}), {:5.0} sent, waits {:4.0} / {:4.0} ms, pause {:4.1} s{}{}",
                    speeds().sum::<f64>() / 8.0,
                    speeds().fold(f64::MAX, f64::min),
                    speeds().fold(0.0, f64::max),
                    mean(&|outcome| outcome.sent),
                    mean(&|outcome| outcome.waited.0),
                    mean(&|outcome| outcome.waited.1),
                    outcomes.iter().map(|outcome| outcome.longest_pause).fold(0.0, f64::max),
                    if line.download {
                        format!(", the download {:.0} KB/s", mean(&|outcome| outcome.download))
                    } else {
                        String::new()
                    },
                    if ended > 0 {
                        format!(", {ended} ENDED {:?}", outcomes.iter().flat_map(|outcome| &outcome.ended).next())
                    } else {
                        String::new()
                    },
                )
            })
        })
        .collect();
    for thread in threads {
        println!("{}", thread.join().unwrap());
    }
}

/// How much of the game arrives in percent, in the seconds 0 to 5, 5 to 15 and 15 to 40 after the server stood still for
/// two of them. What all clients send waits in one buffer, of which the server takes so many datagrams per second.
fn after_a_stop(clients: usize, buffer: usize, rate: usize) -> [f64; 3] {
    const LOAD: usize = 1500;
    let (stop, end) = (5000..7000, 47_000);
    let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let mut players: Vec<_> = (0..clients).map(|_| (Session::new(1400, ip, 0), Session::new(1400, ip, 0))).collect();
    let (mut down, mut up) = (VecDeque::<(i64, usize, Bytes)>::new(), VecDeque::<(usize, Bytes)>::new());
    let mut arrived = [0; 3];
    for now in 0..end {
        let stands_still = stop.contains(&now);
        while down.front().is_some_and(|(at, ..)| *at <= now) {
            let (_, index, datagram) = down.pop_front().unwrap();
            _ = players[index].1.receive(now, datagram);
        }
        let takes = if stands_still { 0 } else { rate * (now as usize + 1) / 1000 - rate * now as usize / 1000 };
        for (index, datagram) in up.drain(..takes.min(up.len())) {
            _ = players[index].0.receive(now, datagram);
            while players[index].0.poll_message().is_some() {}
        }
        for (index, (server, client)) in players.iter_mut().enumerate() {
            // Never all at the same time
            let now_here = now + index as i64;
            if now_here % 50 == 0 && server.closed().is_none() && client.closed().is_none() {
                send(client, now, 120);
                if !stands_still {
                    send(server, now, LOAD);
                }
            }
            if now_here % 10 == 0 {
                client.tick(now);
                if !stands_still {
                    server.tick(now);
                }
            }
            down.extend(std::iter::from_fn(|| server.poll_transmit()).map(|datagram| (now + 5, index, datagram)));
            for datagram in std::iter::from_fn(|| client.poll_transmit()) {
                if up.len() < buffer {
                    up.push_back((index, datagram));
                }
            }
            for message in std::iter::from_fn(|| client.poll_message()) {
                match now - stop.end {
                    ..0 => {}
                    0..5000 => arrived[0] += message.len(),
                    5000..15_000 => arrived[1] += message.len(),
                    _ => arrived[2] += message.len(),
                }
            }
        }
    }
    let all = (LOAD * 20 * clients) as f64 / 100.0;
    [arrived[0] as f64 / (5.0 * all), arrived[1] as f64 / (10.0 * all), arrived[2] as f64 / (25.0 * all)]
}

/// While the buffer gets empty, every acknowledgement is late
#[test]
fn a_full_buffer_gets_empty_again() {
    let arrived = after_a_stop(20, 1300, 1600);
    assert!(arrived.iter().all(|part| *part > 95.0), "{arrived:?}");
}

/// `cargo test -p rak-rs --release --test slow_lines how_a_full -- --ignored --nocapture`
#[test]
#[ignore = "prints a table"]
fn how_a_full_buffer_gets_empty_again() {
    let cases = [6400, 1600, 400].into_iter().flat_map(|buffer| [5000, 8000, 12_000].map(|rate| (buffer, rate)));
    let threads: Vec<_> = cases
        .map(|(buffer, rate)| (buffer, rate, std::thread::spawn(move || after_a_stop(100, buffer, rate))))
        .collect();
    for (buffer, rate, thread) in threads {
        println!("room for {buffer:5}, {rate:6} per second: {:4.0?} %", thread.join().unwrap());
    }
}
