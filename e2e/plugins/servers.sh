#!/usr/bin/env bash
# Downloads the servers and plugins of servers.txt into a directory, and lets the servers unpack themselves there, so
# that the scenarios need nobody outside. Does nothing twice.
# Usage: servers.sh <directory>
set -euo pipefail
list=$(cd "$(dirname "$0")" && pwd)/servers.txt
mkdir -p "$1"
cd "$1"

sum() { if command -v sha256sum > /dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1; }

get() {
  if [ -f "$2" ] && [ "$(sum "$2")" = "$1" ]; then return; fi
  curl --fail --silent --show-error --location --retry 5 --retry-all-errors --output "$2.part" "$3"
  if [ "$(sum "$2.part")" != "$1" ]; then
    echo "$3 has another checksum than in servers.txt" >&2
    return 1
  fi
  mv "$2.part" "$2"
}

# In a directory for each, with everything that a server downloads or makes before it needs a world
unpack() {
  if [ "$(cat "$1/unpacked" 2> /dev/null)" = "$(sum "$1.jar")" ]; then return; fi
  local attempt
  for attempt in 1 2 3 4; do
    rm -rf "$1"
    mkdir "$1"
    # Without the EULA, they end after that
    if (cd "$1" && java "${@:2}" -jar "../$1.jar" nogui > unpack.log 2>&1); then break; fi
    tail -n 50 "$1/unpack.log" >&2
    if [ "$attempt" = 4 ]; then return 1; fi
    # They download from Mojang, which doesn't always answer, and they only try once
    sleep $((attempt * 15))
  done
  rm -rf "$1"/{logs,eula.txt,server.properties,unpack.log}
  sum "$1.jar" > "$1/unpacked"
}

all() {
  local job failed=0
  for job in $(jobs -p); do wait "$job" || failed=1; done
  return "$failed"
}

while read -r checksum name url; do get "$checksum" "$name" "$url" & done < "$list"
all
unpack paper -Dpaperclip.patchonly=true &
unpack folia -Dpaperclip.patchonly=true &
unpack fabric &
all
