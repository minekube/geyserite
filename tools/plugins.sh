#!/usr/bin/env bash
# Builds the plugins for the program of this checkout, tests them, and lets players join real servers with them.
# Needs Java 25, and `cargo build -p geyserite-standalone` before it. e2e/README.md describes the scenarios.
# Usage: tools/plugins.sh [scenario...]
set -euo pipefail
cd "$(dirname "$0")/.."
target=$(cd "${CARGO_TARGET_DIR:-target}" && pwd)
if command -v cygpath > /dev/null; then target=$(cygpath -m "$target"); fi
servers=${GEYSERITE_PLUGINS_SERVERS:-$target/plugins/servers}

case "$(uname -sm)" in
  "Linux x86_64") name=linux-amd64 ;;
  "Linux aarch64") name=linux-arm64 ;;
  "Darwin arm64") name=darwin-arm64 ;;
  MINGW*x86_64 | MSYS*x86_64) name=windows-amd64.exe ;;
  *) echo "There is no plugin for $(uname -sm)" >&2; exit 1 ;;
esac
# What was built on a system with an older glibc than the releases runs there as well, but the plugin takes the other one
if [ "${name%-*}" = linux ] && ! grep -aq "GLIBC_2.36" "$(ldd "$(command -v bash)" | awk '/libc.so.6/ { print $3 }')"; then
  name=$name-musl
fi
program=$target/plugins/programs/geyserite-$name
mkdir -p "$target/plugins/programs"
suffix=""
case "$name" in *.exe) suffix=.exe ;; esac
cp "${GEYSERITE_BIN:-$target/debug/geyserite$suffix}" "$program"

e2e/plugins/servers.sh "$servers" & downloads=$!
# In CI nothing may stay behind, as Windows can't save the cache while a daemon has it open
(cd plugins && GEYSERITE_BIN=$program ./gradlew ${CI:+--no-daemon} :common:test dist --console=plain "-Pprograms=$target/plugins/programs")
wait $downloads
rm -rf "$target/plugins/jars"
cp -R plugins/build/dist "$target/plugins/jars"

GEYSERITE_PLUGINS_SERVERS=$servers GEYSERITE_PLUGINS_JARS=$target/plugins/jars GEYSERITE_PLUGINS_PROGRAM=$program \
  cargo test --locked -p geyserite-test-harness --test plugins -- "$@"
