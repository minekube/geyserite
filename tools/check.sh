#!/bin/sh
# Everything about the code that is right or wrong without running it. CI runs the same, the tests are extra.
#
# Needs two tools: cargo install --locked cargo-deny@0.22.3 cargo-shear@1.14.1
# Their versions are also in .github/workflows/ci.yml and advisories.yml. Renovate doesn't know this file.
# Which lints there are, and why, is in Cargo.toml and clippy.toml. The rules for packages are in deny.toml.
cd "$(dirname "$0")/.." || exit

# Of rustc, clippy and Cargo itself
export CARGO_BUILD_WARNINGS=deny

# All of them run, so that one run shows everything
failed=
check() {
    echo "== $*"
    "$@" || failed="$failed
  $*"
}

check cargo fmt --check
# Dependencies that nothing uses, and files that no `mod` names
check cargo shear --locked --deny-warnings
check cargo deny --locked check bans licenses sources
check cargo clippy --workspace --all-targets --locked --keep-going
# The tests that only run when somebody asks for them
check cargo clippy -p geyserite-test-harness --test "*" --locked --keep-going

[ -z "$failed" ] || { echo "Failed:$failed"; exit 1; }
