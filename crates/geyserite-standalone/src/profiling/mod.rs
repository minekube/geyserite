//! Shows where the running binary spends its processor time and its memory.
//!
//! The results name functions and count things. They never name players, addresses or tokens.
//!
//! No Java counterpart: the JVM has tools of its own for this, like Flight Recorder.

mod command;
#[cfg(unix)]
mod cpu;
#[cfg(unix)]
mod heap;
mod http;
#[cfg(unix)]
mod stack;
#[cfg(unix)]
mod symbols;
#[cfg(windows)]
mod windows;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub use command::command;
pub use http::serve_if_wanted;

use geyserite_core::statistics::ProcessStatistics;
#[cfg(windows)]
use windows::{cpu, heap};

/// The numbers of this moment, one line each
fn statistics() -> String {
    let allocated = heap::allocated_bytes()
        .map_or(String::new(), |bytes| format!("Allocated: {:.1} MiB\n", bytes as f64 / (1024.0 * 1024.0)));
    format!("{allocated}{}", ProcessStatistics::now())
}

/// Writes a result to a file that is not there yet
fn save(folder: &Path, kind: &str, content: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let path = folder.join(format!("{kind}-{seconds}.pb"));
    std::fs::write(&path, content)?;
    Ok(path)
}
