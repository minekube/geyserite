#!/bin/bash
# 100 walking players, and the server gets no processor for 1 and for 2 seconds in turns: stops.sh <image> [limit] [seconds]
#   LOCK=1   lets the server keep its code in memory (agent/program-pages), otherwise it isn't allowed to
set -eu; cd "$(dirname "$0")"
: "${CHUNKS:?a folder with the region files (.mca) of a real overworld}"
lock=0; [ -z "${LOCK:-}" ] || lock=-1
export CHUNKS WALK=1 LATE=1 STALL="${STALL:-1 2}" PATIENCE="${PATIENCE:-20}" SERVER_ENV="--ulimit memlock=$lock:$lock ${SERVER_ENV:-}"
./run.sh "$1" "${2:-60m}" 100 "${3:-60}" >/dev/null
run=$(ls -td out/*/ | head -1); run=${run%/}
cat "$run/about.txt"; bun steady.ts "$run"; bun stalls.ts "$run"; bun late.ts "$run"
