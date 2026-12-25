//! What this build was made from.
//!
//! The program tells it, as its build script finds it out. If this crate had it as a constant, every
//! commit would compile the whole crate again.
//!
//! Ported from: org/geysermc/geyser/BuildData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java-templates/org/geysermc/geyser/BuildData.java

use std::sync::OnceLock;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct BuildData {
    pub branch: &'static str,
    pub commit: &'static str,
    /// 0 for a build made on a developer's machine.
    pub build_number: &'static str,
}

static BUILD: OnceLock<BuildData> = OnceLock::new();

/// Tells what the program was made from. Only the first call counts.
pub fn set(build: BuildData) {
    let _ = BUILD.set(build);
}

fn build() -> &'static BuildData {
    BUILD.get().unwrap_or(&BuildData { branch: "unknown", commit: "unknown", build_number: "0" })
}

pub fn branch() -> &'static str {
    build().branch
}

pub fn commit() -> &'static str {
    build().commit
}

/// The version with the commit, such as `git-main-4dd3f2d`.
pub fn git_version() -> String {
    format!("git-{}-{}", branch(), commit().get(..7).unwrap_or(commit()))
}

pub fn build_number() -> i32 {
    build().build_number.parse().unwrap_or(0)
}

/// Whether this comes from a build server, and not from a developer's machine.
pub fn is_production() -> bool {
    build_number() != 0
}
