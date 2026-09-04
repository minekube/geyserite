#!/bin/sh
# Behavioral regression for the strict Maven lock checker. Run inside the
# pinned Maven image so its sha256sum/cmp/find behavior matches Docker builds.
set -eu

checker=${1:?checker path is required}
tmp=$(mktemp -d)
cleanup() {
  rm -rf "$tmp"
}
trap cleanup EXIT HUP INT TERM

repo="$tmp/repository"
lock="$tmp/maven-dependencies.sha256"
mkdir -p "$repo/example"
printf '%s' locked >"$repo/example/locked.jar"
sha256sum "$repo/example/locked.jar" | sed "s#$repo/##" >"$lock"

# `_remote.repositories` is Maven's sole normalized marker and must not make a
# valid lock fail.
printf '%s\n' marker >"$repo/example/_remote.repositories"
"$checker" "$repo" "$lock"
[ ! -e "$repo/example/_remote.repositories" ] || exit 1

for extra in injected.jar injected.pom; do
  printf '%s' injected >"$repo/example/$extra"
  if "$checker" "$repo" "$lock" >/dev/null 2>&1; then
    printf '%s\n' "Maven lock checker accepted an injected artifact" >&2
    exit 1
  fi
  rm -f "$repo/example/$extra"
done

printf '%s\n' "Maven lock set regression: PASS"
