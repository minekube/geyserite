#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM

javac -d "$tmp/classes" \
  "$root/src/main/java/com/minekube/geyserite/e2e/MarkerClock.java" \
  "$root/src/test/java/com/minekube/geyserite/e2e/MarkerClockTest.java"
java -cp "$tmp/classes" com.minekube.geyserite.e2e.MarkerClockTest
