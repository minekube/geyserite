#!/bin/sh
# Verify the complete resolved Maven repository against the committed lock.
# Maven alone does not reject an extra artifact in its local repository.
set -eu

repo=${1:?Maven repository path is required}
lock=${2:?Maven lock path is required}

fail() {
  printf '%s\n' "$1" >&2
  exit 1
}

[ -d "$repo" ] || fail "Maven lock repository is unavailable"
[ -f "$lock" ] || fail "Maven lock manifest is unavailable"

# Maven creates this repository-origin marker next to artifacts. It is the only
# intentionally untracked regular file type: delete it before comparing the
# complete regular-file set. Any other metadata or artifact is rejected.
find "$repo" -type f -name _remote.repositories -delete

# Do not silently ignore symlinks, devices, sockets, or other non-file entries.
if find "$repo" -mindepth 1 ! -type d ! -type f -print -quit | grep -q .; then
  fail "Maven lock repository contains an unsupported entry"
fi

actual=$(mktemp)
expected=$(mktemp)
unsorted_expected=$(mktemp)
cleanup() {
  rm -f "$actual" "$expected" "$unsorted_expected"
}
trap cleanup EXIT HUP INT TERM

(
  cd "$repo"
  find . -type f -print | sed 's#^./##' | LC_ALL=C sort
) >"$actual"

# A lock line is SHA-256, two spaces, then a repository-relative path.
if ! awk '
  {
    digest = substr($0, 1, 64)
    path = substr($0, 67)
    if (length($0) < 67 || substr($0, 65, 2) != "  " || length(digest) != 64 || digest !~ /^[[:xdigit:]]+$/ || path == "") {
      invalid = 1
      next
    }
    print path
  }
  END { exit invalid }
' "$lock" >"$unsorted_expected"; then
  fail "Maven lock manifest is malformed"
fi
LC_ALL=C sort "$unsorted_expected" >"$expected"
if [ ! -s "$expected" ] || ! cmp -s "$expected" "$actual"; then
  fail "Maven lock repository path set differs from manifest"
fi
if ! (cd "$repo" && sha256sum -c "$lock" >/dev/null); then
  fail "Maven lock artifact digest differs from manifest"
fi
