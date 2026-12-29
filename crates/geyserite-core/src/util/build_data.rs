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

/// The Geyser this is a port of, in the words of the `git.properties` in its jar. Whoever ships the
/// program can read them from its file, so they have to stay one text.
pub const GEYSER_GIT_PROPERTIES: &str =
    "git.commit.id=1e292fe20d4a38bf5230cb49df1ebfa85af50a12\ngit.build.version=2.13.0-SNAPSHOT\n";

/// The version with the commit, such as `git-main-2f3d7e8`.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_geyser_of_the_submodule() {
        let git = std::process::Command::new("git")
            .args(["ls-tree", "--object-only", "HEAD", "upstream/GeyserMC/Geyser"])
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .output();
        // Source without its repository has nothing to compare with
        let Some(git) = git.ok().filter(|git| git.status.success()) else { return };
        let pin = String::from_utf8(git.stdout).unwrap();
        assert!(GEYSER_GIT_PROPERTIES.starts_with(&format!("git.commit.id={}\n", pin.trim())), "the pin is {pin}");
    }
}
