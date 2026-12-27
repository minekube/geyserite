//! What the system knows about the process, only on Linux

use std::fmt;
use std::fs::read_to_string;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};

pub struct Numbers {
    /// In bytes, like all the others
    rss: u64,
    anon: u64,
    file: u64,
    most: u64,
    /// Of the container, if it has one
    group: Option<(u64, u64)>,
    /// Of all threads since the start
    pub cpu: Duration,
}

impl Numbers {
    pub const HEADER: &str =
        "players    rss   anon   file   most  group   peak    cpu  join: 50 %, slowest | trip: 50 %, 99 %, slowest";

    pub fn of(process: u32) -> Result<Self> {
        let directory = PathBuf::from(format!("/proc/{process}"));
        let status = read_to_string(directory.join("status")).context("the proxy is gone, or this is no Linux")?;
        let field = |name: &str| {
            let line = status.lines().find_map(|line| line.strip_prefix(name)).with_context(|| format!("no {name}"))?;
            anyhow::Ok(line.trim_end_matches("kB").trim().parse::<u64>()? * 1024)
        };
        // The name of the program is in brackets and can have spaces
        let stat = read_to_string(directory.join("stat"))?;
        let stat: Vec<&str> = stat.rsplit_once(')').context("no name in stat")?.1.split_whitespace().collect();
        // `utime` and `stime` in hundredths of a second
        let cpu = stat[11].parse::<u64>()? + stat[12].parse::<u64>()?;
        Ok(Self {
            rss: field("VmRSS:")?,
            anon: field("RssAnon:")?,
            file: field("RssFile:")?,
            most: field("VmHWM:")?,
            group: group(&directory),
            cpu: Duration::from_millis(cpu * 10),
        })
    }
}

/// `memory.current` and `memory.peak`. Nothing if the process is in the same group as this one, which would
/// be about both of them.
fn group(directory: &Path) -> Option<(u64, u64)> {
    let theirs = read_to_string(directory.join("cgroup")).ok()?;
    if theirs == read_to_string("/proc/self/cgroup").ok()? {
        return None;
    }
    let path = theirs.lines().find_map(|line| line.strip_prefix("0::/"))?;
    let read = |name| read_to_string(Path::new("/sys/fs/cgroup").join(path).join(name)).ok()?.trim().parse().ok();
    Some((read("memory.current")?, read("memory.peak")?))
}

impl fmt::Display for Numbers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
        for bytes in [self.rss, self.anon, self.file, self.most] {
            write!(f, "{:>6.1} ", mib(bytes))?;
        }
        match self.group {
            Some((now, peak)) => write!(f, "{:>6.1} {:>6.1}", mib(now), mib(peak)),
            None => write!(f, "{:>6} {:>6}", "-", "-"),
        }
    }
}

/// The values at these places of all of them, from 0 for the lowest to 1 for the highest
pub fn at<const N: usize>(times: &[Duration], places: [f64; N]) -> String {
    let mut times = times.to_vec();
    times.sort();
    let Some(last) = times.len().checked_sub(1) else { return "none".to_owned() };
    places.map(|place| format!("{:.1} ms", times[(last as f64 * place) as usize].as_secs_f64() * 1000.0)).join(", ")
}
