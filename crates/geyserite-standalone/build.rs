//! Tells `src/main.rs` what the build is made from: the branch, the commit, and the number the build
//! server gives the build.

use std::env;
use std::process::Command;

fn main() {
    for variable in ["GEYSERITE_BRANCH", "GEYSERITE_COMMIT", "GEYSERITE_BUILD_NUMBER"] {
        println!("cargo:rerun-if-env-changed={variable}");
    }
    for file in ["HEAD", "logs/HEAD"] {
        if let Some(path) = git(&["rev-parse", "--path-format=absolute", "--git-path", file]) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    // A container is built without the repository, so the environment can tell instead
    let given = |variable| env::var(variable).ok().filter(|value| !value.is_empty());
    let known = |variable, arguments: &[&str]| {
        given(variable).or_else(|| git(arguments)).unwrap_or_else(|| "unknown".to_owned())
    };
    let number = given("GEYSERITE_BUILD_NUMBER").unwrap_or_else(|| "0".to_owned());
    println!("cargo:rustc-env=GEYSERITE_BRANCH={}", known("GEYSERITE_BRANCH", &["rev-parse", "--abbrev-ref", "HEAD"]));
    println!("cargo:rustc-env=GEYSERITE_COMMIT={}", known("GEYSERITE_COMMIT", &["rev-parse", "HEAD"]));
    println!("cargo:rustc-env=GEYSERITE_BUILD_NUMBER={number}");
}

/// What git prints, or nothing if the source does not come with a repository.
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (output.status.success() && !text.is_empty()).then_some(text)
}
