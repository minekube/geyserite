//! Compresses batches without a new state for each of them, which takes 353 KB

use std::io;
use std::sync::{Mutex, PoisonError};

use flate2::{Compress, Compression, FlushCompress, Status};

/// How many states wait for the next batch. Whoever finds none makes one, so nobody waits.
const MOST_IDLE: usize = 2;

/// With the level they were made for.
static IDLE: Mutex<Vec<(u32, Compress)>> = Mutex::new(Vec::new());

fn idle() -> std::sync::MutexGuard<'static, Vec<(u32, Compress)>> {
    IDLE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Appends the compressed data to `output`.
pub(super) fn deflate(data: &[u8], level: u32, output: &mut Vec<u8>) -> io::Result<()> {
    let state = {
        let mut idle = idle();
        idle.iter().position(|(of, _)| *of == level).map(|index| idle.swap_remove(index).1)
    };
    let mut state = state.unwrap_or_else(|| Compress::new(Compression::new(level), false));
    loop {
        let read = state.total_in() as usize;
        // Batches mostly get this small, and it grows if they don't
        output.reserve((data.len() - read) / 2 + 64);
        if state.compress_vec(&data[read..], output, FlushCompress::Finish)? == Status::StreamEnd {
            break;
        }
    }
    state.reset();
    let mut idle = idle();
    if idle.len() == MOST_IDLE {
        // Rather those of the level that is used now
        idle.remove(0);
    }
    idle.push((level, state));
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};

    use flate2::read::DeflateDecoder;
    use flate2::write::DeflateEncoder;

    use super::*;

    fn deflated(text: &[u8], level: u32) -> Vec<u8> {
        let mut output = vec![9];
        deflate(text, level, &mut output).unwrap();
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

                // Blocks also end where the room for the output does, which only big batches notice
                let mut encoder = DeflateEncoder::new(Vec::new(), Compression::new(level));
                encoder.write_all(text).unwrap();
                let usual = encoder.finish().unwrap();
                let is_big = text.len() > 100_000;
                assert!(used == usual || is_big && used.len() < usual.len() * 101 / 100, "{what}");
            }
            assert!(idle().len() <= MOST_IDLE);
        }
    }
}
