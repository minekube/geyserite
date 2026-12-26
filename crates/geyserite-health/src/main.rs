//! `geyserite --health` as a program of its own, for containers.
//!
//! No Java counterpart: Geyser has no such command. Before the first line of `geyserite` runs, the
//! system already reads and rewrites megabytes of it. The server has to give those up again and again
//! if its memory is limited.

fn main() -> std::process::ExitCode {
    geyserite_health::run(std::path::Path::new("."))
}
