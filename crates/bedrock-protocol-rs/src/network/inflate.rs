//! Decompresses batches without a new state for each of them
//!
//! Ported from: org/cloudburstmc/protocol/common/util/Zlib.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/common/src/main/java/org/cloudburstmc/protocol/common/util/Zlib.java

use std::io;
use std::sync::{Mutex, PoisonError};

use flate2::{Decompress, FlushDecompress, Status};

/// How many states wait for the next batch. Whoever finds none makes one, so nobody waits.
const MOST_IDLE: usize = 2;

static IDLE: Mutex<Vec<Decompress>> = Mutex::new(Vec::new());

fn idle() -> std::sync::MutexGuard<'static, Vec<Decompress>> {
    IDLE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The decompressed data, or `None` if it is more than `most`. Of a stream that ends too early it is what could be
/// read, as in Java. The readers of flate2 refuse such a stream since 1.1.11.
pub(super) fn inflate(data: &[u8], most: usize) -> io::Result<Option<Vec<u8>>> {
    let state = idle().pop();
    let mut state = state.unwrap_or_else(|| Decompress::new(false));
    let mut output = Vec::with_capacity((data.len() * 4).clamp(256, most));
    loop {
        let (read, written) = (state.total_in() as usize, output.len());
        // Only a state that went well is used again
        let status = state.decompress_vec(&data[read..], &mut output, FlushDecompress::None)?;
        if output.len() > most {
            return Ok(None);
        }
        if status == Status::StreamEnd || output.len() == written {
            break;
        }
        if output.len() == output.capacity() {
            output.reserve(output.len().min(most + 1 - output.len()));
        }
    }
    state.reset(false);
    let mut idle = idle();
    if idle.len() < MOST_IDLE {
        idle.push(state);
    }
    Ok(Some(output))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::write::DeflateEncoder;
    use flate2::Compression;

    use super::*;

    const MOST: usize = 10_000_000;

    fn deflated(text: &[u8]) -> Vec<u8> {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::new(6));
        encoder.write_all(text).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn a_used_state_reads_what_a_new_one_does() {
        let texts = [0usize, 1, 700, 40_000, 3_000_000]
            .map(|size| (0..size).map(|at| (at * at / 7 % 251) as u8 ^ (at >> 9) as u8).collect::<Vec<_>>());
        for text in texts.iter().chain(&texts) {
            let data = deflated(text);
            assert!(inflate(&data, MOST).unwrap().unwrap() == *text, "{} bytes", text.len());
            // With something behind it
            assert!(inflate(&[&data[..], &[1, 2, 3]].concat(), MOST).unwrap().unwrap() == *text);
            // One that ends too early gives as much as a new state would, and not the rest of the one before
            let cut = &data[..data.len() / 2];
            let read = inflate(cut, MOST).unwrap().unwrap();
            assert!(text.starts_with(&read) && read.len() >= text.len() / 4, "{} of {}", read.len(), text.len());
            idle().clear();
            assert!(inflate(cut, MOST).unwrap().unwrap() == read);
        }
        assert!(idle().len() <= MOST_IDLE);
    }

    #[test]
    fn a_broken_batch_does_not_harm_the_next_one() {
        let text = [7; 5000];
        let good = deflated(&text);
        for _ in 0..3 {
            // A block of a type that doesn't exist
            assert!(inflate(&[7, 0, 0], MOST).is_err());
            assert_eq!(inflate(&good, MOST).unwrap().unwrap(), text);
        }
    }

    #[test]
    fn nothing_gets_larger_than_allowed() {
        let bomb = deflated(&vec![0; 5_000_000]);
        assert!(inflate(&bomb, 4_999_999).unwrap().is_none());
        assert_eq!(inflate(&bomb, 5_000_000).unwrap().unwrap().len(), 5_000_000);
    }
}
