#!/bin/sh
# How many players fit into 64 MiB? Builds the image of this checkout, starts it with that as a hard limit and
# lets players join. Needs Linux, Docker and Rust. For example:
#
#   e2e/memory.sh --players 10,50,100 --worlds 20 --transport nethernet
#
# What the options and the numbers mean is in crates/geyserite-test-harness/tests/memory/main.rs.
set -eu
cd "$(dirname "$0")/.."
docker build --quiet --tag geyserite:memory .
# Only the image has to be as fast and as small as the release, not the clients
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
exec cargo test --release -p geyserite-test-harness --test memory -- --image geyserite:memory --memory 64m "$@"
