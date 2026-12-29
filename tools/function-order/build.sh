#!/bin/sh
# Builds the program as it is released. On Linux the functions that run lie next to each other, see README.md.
# Arguments go to cargo.
set -eu
cd "$(dirname "$0")/../.."
if [ "$(uname -s)" != Linux ]; then
    exec cargo build --locked --release -p geyserite-standalone "$@"
fi

# With the types in the names, or one name stands for all copies of a generic function
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C symbol-mangling-version=v0"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$PWD/tools/function-order/ordering-cc.sh"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER"
# Alpine
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="$CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER"
if [ -e /etc/alpine-release ]; then
    # Its gcc compresses what is for debuggers, which the lld of Rust can not read there
    export CFLAGS="${CFLAGS:+$CFLAGS }-gz=none"
fi
# Cargo doesn't notice when only the list has changed
target=${CARGO_TARGET_DIR:-target}
# Since Rust 1.101 the files of a build are in a folder for each crate
rm -f "$target"/release/deps/geyserite-* "$target"/release/build/geyserite-standalone/*/out/geyserite*
cargo build --locked --release -p geyserite-standalone "$@"

# rustc hides what a linker says that succeeds. The program works without the order, so this is only a warning.
report=$(cat "$target"/release/deps/geyserite-*.function-order "$target"/release/build/geyserite-standalone/*/out/geyserite*.function-order 2>/dev/null || true)
[ -n "$report" ] || report="not used: the linker was not called"
echo "Order of the functions $report"
warn() { if [ "${GITHUB_ACTIONS:-}" = true ]; then echo "::warning::$1"; else echo "warning: $1" >&2; fi; }
case $report in
used:*)
    echo "$report" | awk '{ exit !($2 * 3 >= $4 * 2) }' ||
        warn "Less than two thirds of the functions in tools/function-order/functions.txt were found, record it again"
    ;;
*) warn "The functions are not in order, $report" ;;
esac
