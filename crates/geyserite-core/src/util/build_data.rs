//! What this build was made from, which the build script finds out.
//!
//! Ported from: org/geysermc/geyser/BuildData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java-templates/org/geysermc/geyser/BuildData.java

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BRANCH: &str = env!("GEYSERITE_BRANCH");
pub const COMMIT: &str = env!("GEYSERITE_COMMIT");
/// 0 for a build made on a developer's machine.
pub const BUILD_NUMBER: &str = env!("GEYSERITE_BUILD_NUMBER");

/// The version with the commit, such as `git-main-4dd3f2d`.
pub fn git_version() -> String {
    format!("git-{BRANCH}-{}", COMMIT.get(..7).unwrap_or(COMMIT))
}

pub fn build_number() -> i32 {
    BUILD_NUMBER.parse().unwrap_or(0)
}

/// Whether this comes from a build server, and not from a developer's machine.
pub fn is_production() -> bool {
    build_number() != 0
}
