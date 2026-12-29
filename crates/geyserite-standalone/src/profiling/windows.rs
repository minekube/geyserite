//! What a profile says on Windows, where neither the allocator nor the system tell what it needs
//!
//! No Java counterpart: the JVM has tools of its own for this, like Flight Recorder.

pub mod cpu {
    use std::time::Duration;

    pub fn record(_: Duration) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!("Only Geyserite for Linux and macOS can record what runs. {}", super::INSTEAD)
    }

    pub fn functions(duration: Duration) -> anyhow::Result<String> {
        record(duration).map(|_| String::new())
    }
}

pub mod heap {
    use std::path::Path;

    /// The allocator doesn't count it, and Java has no such function
    pub fn allocated_bytes() -> Option<usize> {
        None
    }

    pub fn profile(_: &Path) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!("Only Geyserite for Linux and macOS knows what is allocated. {}", super::INSTEAD)
    }

    pub fn functions(folder: &Path) -> anyhow::Result<String> {
        profile(folder).map(|_| String::new())
    }
}

const INSTEAD: &str = "On Windows there is only \"geyser profile stats\"";
