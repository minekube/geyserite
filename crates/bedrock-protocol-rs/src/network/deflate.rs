//! Compresses batches without a new state for each of them, which takes about 400 KB, and decompresses them
//!
//! Ported from: org/cloudburstmc/protocol/common/util/Zlib.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/common/src/main/java/org/cloudburstmc/protocol/common/util/Zlib.java

use std::io;
use std::sync::{Mutex, PoisonError};

use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};

use super::shared_blocks;

/// How many states wait for the next batch. Whoever finds none makes one, so nobody waits.
const MOST_IDLE: usize = 2;

/// With the level they were made for.
static IDLE: Mutex<Vec<(u32, Compress)>> = Mutex::new(Vec::new());

fn idle() -> std::sync::MutexGuard<'static, Vec<(u32, Compress)>> {
    IDLE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A state for this level, which has to be given back
fn take_state(level: u32) -> Compress {
    let state = {
        let mut idle = idle();
        idle.iter().position(|(of, _)| *of == level).map(|index| idle.swap_remove(index).1)
    };
    state.unwrap_or_else(|| Compress::new(Compression::new(level), false))
}

fn give_back(level: u32, mut state: Compress) {
    state.reset();
    let mut idle = idle();
    if idle.len() == MOST_IDLE {
        // Rather those of the level that is used now
        idle.remove(0);
    }
    idle.push((level, state));
}

/// Appends the compressed data to `output`. The data comes in parts, so that nobody has to put them
/// together first. A large part is only compressed once for all batches that have it.
pub(super) fn deflate<'a>(
    parts: impl IntoIterator<Item = &'a [u8]>,
    size: usize,
    level: u32,
    output: &mut Vec<u8>,
) -> io::Result<()> {
    let mut state = take_state(level);
    // Batches mostly get this small, and it grows if they don't
    output.reserve(size / 2 + 64);
    for part in parts {
        if shared_blocks::is_worth_it(part) {
            end_block(&mut state, output)?;
            if shared_blocks::append(part, level, output, |blocks| deflate_blocks(part, level, blocks)) {
                continue;
            }
        }
        compress(&mut state, part, output)?;
    }
    while state.compress_vec(&[], output, FlushCompress::Finish)? != Status::StreamEnd {
        output.reserve(64);
    }
    give_back(level, state);
    Ok(())
}

/// Compresses data into blocks that can be between any others
fn deflate_blocks(data: &[u8], level: u32, output: &mut Vec<u8>) -> io::Result<()> {
    let mut state = take_state(level);
    output.reserve(data.len() / 2 + 64);
    compress(&mut state, data, output)?;
    end_block(&mut state, output)?;
    give_back(level, state);
    Ok(())
}

fn compress(state: &mut Compress, mut data: &[u8], output: &mut Vec<u8>) -> io::Result<()> {
    while !data.is_empty() {
        output.reserve(64);
        let before = state.total_in();
        state.compress_vec(data, output, FlushCompress::None)?;
        data = &data[(state.total_in() - before) as usize..];
    }
    Ok(())
}

/// Writes everything that was compressed, up to a whole byte. What follows refers to nothing before it.
fn end_block(state: &mut Compress, output: &mut Vec<u8>) -> io::Result<()> {
    if state.total_in() == 0 {
        return Ok(());
    }
    loop {
        output.reserve(64);
        state.compress_vec(&[], output, FlushCompress::Full)?;
        // Otherwise there may be more
        if output.len() < output.capacity() {
            return Ok(());
        }
    }
}

/// The decompressed data, or `None` if it is more than `most`. Of a stream that ends too early it is what could be
/// read, as in Java. The readers of flate2 refuse such a stream since 1.1.11.
pub(super) fn inflate(data: &[u8], most: usize) -> io::Result<Option<Vec<u8>>> {
    let mut state = Decompress::new(false);
    let mut output = Vec::with_capacity((data.len() * 4).clamp(256, most));
    loop {
        let (read, written) = (state.total_in() as usize, output.len());
        let status = state.decompress_vec(&data[read..], &mut output, FlushDecompress::None)?;
        if output.len() > most {
            return Ok(None);
        }
        if status == Status::StreamEnd || output.len() == written {
            return Ok(Some(output));
        }
        if output.len() == output.capacity() {
            output.reserve(output.len().min(most + 1 - output.len()));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};

    use flate2::read::DeflateDecoder;
    use flate2::write::DeflateEncoder;

    use super::*;

    /// Batches with chunks that some of them share, and small packets between them
    #[test]
    fn a_client_reads_the_same_from_shared_blocks() {
        let chunk = |seed: u32, size: u32| -> Vec<u8> {
            // Some of it repeats, also from one chunk to the next
            (0..size).map(|at| if at % 64 < 40 { (at % 7) as u8 } else { ((at ^ seed).wrapping_mul(0x9E37_79B9) >> 27) as u8 }).collect()
        };
        let chunks = [chunk(1, 8192), chunk(2, 60_000), chunk(3, 100_000), chunk(4, 500_000), chunk(5, 8191), chunk(6, 700_000)];
        let small = chunk(7, 900);
        for level in [0, 1, 3, 6, 9] {
            for batch in [&[1, 2][..], &[2, 1, 2], &[0], &[3, 0, 5, 2, 1], &[4, 1, 1], &[2, 1, 2]] {
                for with_small in [false, true] {
                    let mut parts: Vec<&[u8]> = Vec::new();
                    for index in batch {
                        parts.push(if with_small { &small[*index..] } else { &[] });
                        parts.push(&chunks[*index]);
                    }
                    if with_small {
                        parts.push(&small);
                    }
                    let expected = parts.concat();
                    let mut output = Vec::new();
                    deflate(parts.iter().copied(), expected.len(), level, &mut output).unwrap();
                    let mut read = Vec::new();
                    DeflateDecoder::new(&output[..]).read_to_end(&mut read).unwrap();
                    assert!(read == expected, "level {level}, {batch:?}");
                    assert!(inflate(&output, 10_000_000).unwrap().unwrap() == expected);

                    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::new(level));
                    encoder.write_all(&expected).unwrap();
                    let usual = encoder.finish().unwrap().len();
                    assert!(output.len() <= usual * 11 / 10 + 400 * batch.len(), "{} instead of {usual}, {batch:?}", output.len());
                }
            }
        }
    }

    fn deflated(text: &[u8], level: u32) -> Vec<u8> {
        let mut output = vec![9];
        deflate(text.chunks(1000), text.len(), level, &mut output).unwrap();
        assert_eq!(output.remove(0), 9);
        output
    }

    #[test]
    fn a_used_state_writes_what_a_new_one_does() {
        let texts = [0usize, 1, 700, 40_000, 3_000_000]
            .map(|size| (0..size).map(|at| (at * at / 7 % 251) as u8 ^ (at >> 9) as u8).collect::<Vec<_>>());
        for level in [1, 6, 7, 1] {
            for text in texts.iter().chain(&texts) {
                let what = format!("{} bytes, level {level}", text.len());
                let used = deflated(text, level);
                idle().clear();
                assert!(used == deflated(text, level), "{what}");

                let mut read = Vec::new();
                DeflateDecoder::new(&used[..]).read_to_end(&mut read).unwrap();
                assert!(read == *text, "{what}");

                // Where the blocks end depends on how the data gets in, but that hardly changes the size
                let mut encoder = DeflateEncoder::new(Vec::new(), Compression::new(level));
                encoder.write_all(text).unwrap();
                let usual = encoder.finish().unwrap();
                assert!(used.len() <= usual.len() * 101 / 100 + 16, "{what}");
            }
            assert!(idle().len() <= MOST_IDLE);
        }
    }
}
