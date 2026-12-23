#!/bin/bash
# Joins a running server with CloudburstMC's own NetherNet client, in a container.
#
#   run.sh NETWORK_CHECKOUT geyserite HOST PORT PROTOCOL [world]
#   run.sh NETWORK_CHECKOUT echo HOST PORT      # against the nethernet_echo example
#
# NETWORK_CHECKOUT is a clone of https://github.com/CloudburstMC/Network with transport-nethernet.
# Set DOCKER_NETWORK to the network HOST is in. Not host networking: a client offers no loopback
# candidates, so both sides need an address of their own.
set -euo pipefail

if [[ $# -lt 4 ]]; then
  sed -n '2,10p' "$0" >&2
  exit 2
fi
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
NETWORK="$(cd "$1" && pwd)"
shift

# Built from copies, as Gradle writes into the projects it builds
exec docker run --rm --cpus 2 --memory 2g ${DOCKER_NETWORK:+--network "$DOCKER_NETWORK"} \
  -v "$NETWORK":/src/network:ro -v "$HERE":/src/interop:ro -v geyserite-interop-gradle:/home/gradle/.gradle \
  gradle@sha256:05d38d400f4d2b452a69b2484948a1931d594293870cab58523c06a9ced21f93 \
  bash -c 'mkdir /java && cp -r /src/network /src/interop /java/ && cd /java/interop \
    && GRADLE_USER_HOME=/home/gradle/.gradle gradle --no-daemon -q installDist \
    && cd build/install/nethernet-interop/lib && java -cp "*" interop.InteropClient "$@"' interop "$@"
