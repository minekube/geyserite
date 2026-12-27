#!/bin/bash
# The server with a hard memory limit in one container, 100 real clients and their Java servers in another one.
#
#   run.sh <image> <limit> <players> [seconds for each step]      for example: run.sh geyserite:x 64m 10,50,100 40
#
# TRANSPORT=nethernet   instead of raknet
# WALK=1                everybody walks, chunks come and go. Only this counts as the proof, standing is the best case
# WALK=together         all start in the same moment, so all of them need new chunks in the same moment, every four seconds. Nobody
#                       plays like that, but it is the worst case: 25 to 30 MB more for a second with 100 players
# TIGHTEN=44m           a lower limit as soon as the highest number of players is in the game, for a steady pressure without the start
# STALL="1 2"           as soon as the highest number of players is in the game: the server gets no processor for 1 s, 12 s later for 2 s,
#                       then again from the start, as on a machine that others use too. fine.txt has the memory and the sockets
#                       five times a second, stalls.txt the stops. stalls.ts shows what each of them costs
# PATIENCE=30           a server that only reads its own files again gets this many seconds to recover, otherwise it is stopped at once
# WORLDS=20 MOBS=120    in how many worlds the HIGHEST number of players is spread, and how many mobs each of them sees.
#                       With 10 players and 20 worlds everybody is alone, for groups of five take 10,50,100 or WORLDS=2
# NET="delay 40ms 10ms loss 0.5%"   what `tc netem` does with everything the clients' container sends
# CHUNKS=folder         the region files (.mca) of a real overworld. Without it the
#                       chunks are made up and take three to four times as much memory as real ones
# LATE=1                a line every second how late the players answer the Java servers , see late.ts
# HARNESS=, SOURCES=     the test program `memory` (usually ./harness, see README.md), and the folder it was built from
#
# The clients need up to 4 GB, the server gets 2 processors, no swap, a read-only file system, an empty volume and its
# health check. The results are in out/<time>-<limit>-<transport>/. Only touches the containers, the volume and the network geymem*.
# On a Docker whose kernel has cgroup.memory=nokmem (OrbStack), `kernel` and `sock` are 0 and missing in `current`.
set -u
cd "$(dirname "$0")"
image=$1 limit=$2 players=$3 seconds=${4:-40}
transport=${TRANSPORT:-raknet}
out=$PWD/out/$(date +%d-%H%M%S)-$limit-$transport; mkdir -p "$out"
busybox=rancher/mirrored-library-busybox:1.37.0
log() { echo "$*" | tee -a "$out/about.txt"; }
stop() {
  docker kill -s CONT geymem-server >/dev/null 2>&1; docker stop -t 2 geymem-clients geymem-watch geymem-files geymem-stats geymem-fine geymem-server >/dev/null 2>&1
  docker container prune -f --filter label=geymem=run >/dev/null 2>&1
  docker volume prune -af --filter label=geymem=run >/dev/null 2>&1
  docker network prune -f --filter label=geymem=run >/dev/null 2>&1
}
# Only one measurement at a time on this machine, the others are the benchmarks and the hunt for memory. They wait for geymem-*
others() { docker ps --format '{{.Names}}' --filter name=geybench- --filter name=hunt- | tr '\n' ' '; }
# While this waits, the file `wanted` is here and touched every 5 s. The long benchmarks stop when they see it (younger than 30 s)
[ -z "$(others)" ] || { echo "$(date +%H:%M:%S) waiting for $(others)"; while [ -n "$(others)" ]; do touch wanted; sleep 5; done; rm -f wanted; }
[ -z "$(docker ps -q --filter label=geymem=run)" ] || { echo "a run is going on already"; exit 1; }
stop; trap 'stop; kill $(jobs -p) 2>/dev/null' EXIT
docker network create --label geymem=run geymem >/dev/null || exit 1
docker volume create --label geymem=run geymem-data >/dev/null

log "$(date '+%d.%m. %H:%M'), image $image ($(docker image inspect -f '{{.Id}} {{.Architecture}}' "$image" | cut -c8-24,72-)), limit $limit, $transport, network: ${NET:-as it is}, chunks: ${CHUNKS:-made up}"
log "load$(uptime | sed 's/.*load average[s]*://')"

# What an earlier container has read stays in the page cache and doesn't count for this one: up to 28 MB of the server's own program.
# So its files, and only those, leave the cache before. Without that a limit looks better than it is
docker run --rm --label geymem=cold --mount type=image,source="$image",target=/img geymem:tools bash -c '
  cached() { find /img -type f -size +100k -exec fincore -b -n -o RES {} + | awk "{ all += \$1 } END { printf \"%.1f\", all / 1e6 }"; }
  before=$(cached); find /img -type f -exec dd if={} iflag=nocache count=0 status=none \;; echo "of the image in the page cache: $before MB, before the start $(cached) MB"' > "$out/cold.txt" 2>&1
log "$(tail -1 "$out/cold.txt")"

id=$(docker run -d --label geymem=run --name geymem-server --network geymem --memory "$limit" --memory-swap "$limit" --cpus 2 --read-only --cap-drop ALL \
  -v geymem-data:/data -e GEYSER_JAVA_ADDRESS=geymem-clients -e GEYSER_JAVA_PORT=25565 -e GEYSER_JAVA_AUTH_TYPE=offline \
  -e GEYSER_BEDROCK_TRANSPORT=both -e GEYSER_BEDROCK_WEBRTC_PORT=19133 -e GEYSER_ADVANCED_BEDROCK_VALIDATE_BEDROCK_LOGIN=false -e GEYSER_RAK_RATE_LIMITING_DISABLED=true \
  -e GEYSER_STUN_SERVERS= -e GEYSER_PROFILING_PORT=6060 ${SERVER_ENV:-} "$image") || exit 1
docker run -d --label geymem=run --name geymem-watch --cgroupns host -v /sys/fs/cgroup:/cg:ro -v "$PWD/watch.sh":/watch.sh:ro $busybox sh /watch.sh "$id" >/dev/null
docker run -d --label geymem=run --name geymem-files --memory 100m --pid container:geymem-server --network container:geymem-server --cap-add SYS_PTRACE -v "$PWD/files.sh":/files.sh:ro geymem:tools sh /files.sh 3600 5 >/dev/null
docker run -d --label geymem=run --name geymem-stats --memory 50m --network container:geymem-server -v "$PWD/stats.sh":/stats.sh:ro geymem:tools bash /stats.sh 3600 $([ -n "${STALL:-}" ] && echo 1 || echo 5) >/dev/null
docker run -d --label geymem=run --name geymem-clients --network geymem --cap-add NET_ADMIN --memory 4g --memory-swap 4g --cpus 4 \
  -v "${HARNESS:-$PWD/harness}":/harness:ro -v "${SOURCES:-$(cd ../.. && pwd)}":/build:ro ${CHUNKS:+-v "$CHUNKS":/chunks:ro} geymem:tools sh -c "${NET:+tc qdisc add dev eth0 root netem $NET limit 100000 &&} exec /harness \
  --proxy geymem-server:19132 --java-port 25565 --players $players --worlds ${WORLDS:-20} --mobs ${MOBS:-120} --seconds $seconds --rest ${REST:-15} --transport $transport ${WALK:+--walk ${WALK/#1/yes}} ${CHUNKS:+--chunks /chunks} ${LATE:+--late yes}" >/dev/null || exit 1

# As many connections to the Java servers as there are players, and a few more of its own
[ -z "${TIGHTEN:-}" ] || (until docker logs --tail 1 geymem-files 2>/dev/null | awk -v n="${players##*,}" '{ all = ($10 + 0 >= n + 0) } END { exit !all }'; do
    [ "$(docker inspect -f '{{.State.Running}}' "$id" 2>/dev/null)" = true ] || exit; sleep 1; done; sleep 10
  docker update --memory "$TIGHTEN" --memory-swap "$TIGHTEN" "$id" >/dev/null && log "$(date -u +%H:%M:%S) all ${players##*,} are in, the limit is $TIGHTEN from now on") &
# SIGSTOP goes to the server's own process only
[ -z "${STALL:-}" ] || (docker run -d --label geymem=run --name geymem-fine --memory 100m --network container:geymem-server --cgroupns host -v /sys/fs/cgroup:/cg:ro -v "$PWD/fine.sh":/fine.sh:ro geymem:tools bash /fine.sh "$id" >/dev/null
  until docker logs --tail 1 geymem-files 2>/dev/null | awk -v n="${players##*,}" '{ all = ($10 + 0 >= n + 0) } END { exit !all }'; do
    [ "$(docker inspect -f '{{.State.Running}}' "$id" 2>/dev/null)" = true ] || exit; sleep 1; done; sleep 10
  while :; do for pause in $STALL; do
    [ "$(docker inspect -f '{{.State.Running}}' geymem-clients 2>/dev/null)" = true ] || exit
    start=$(perl -MTime::HiRes=time -e 'printf "%d", time * 1000'); docker kill -s STOP "$id" >/dev/null 2>&1 || exit; sleep "$pause"; docker kill -s CONT "$id" >/dev/null 2>&1; echo "$start $pause" >> "$out/stalls.txt"; sleep 12
  done; done) &
health= beside= stuck=0 locked=
while :; do
  # Two that wait for each other can start in the same moment. Then the numbers of both are worth little
  [ -n "$beside" ] || { beside=$(others); [ -z "$beside" ] || log "$(date -u +%H:%M:%S) NOT ALONE: beside it runs $beside"; }
  state=$(docker inspect -f '{{.State.Status}} {{.State.Health.Status}}' geymem-server)
  [ "$state" = "$health" ] || { log "$(date -u +%H:%M:%S) server $state"; health=$state; }
  [[ $state == running* ]] || break
  [ "$(docker inspect -f '{{.State.Status}}' geymem-clients)" = running ] || break
  # What it asked for at the start. How much of that is there shows `mapped` in memory.txt
  locked=$(docker exec geymem-files awk '/^VmLck/ { print $2, $3 }' /proc/1/status 2>/dev/null || echo "$locked")
  # With too little memory the kernel doesn't end the server, it drops its code and reads it again and again: 20 GB in ten seconds
  # were seen. That is a failure, and it would slow down the whole machine.
  if docker logs --tail 10 geymem-watch 2>/dev/null | awk '$2 > 0 { if (!first) first = $11; last = $11 } END { exit !(last - first > 2500000) }'; then
    stuck=$((stuck + 1)); [ "$stuck" != 1 ] || log "$(date -u +%H:%M:%S) the server reads its own files again all the time, more than 1 GB per second"
    [ "$stuck" -le "${PATIENCE:-0}" ] || { log "$(date -u +%H:%M:%S) FAILED: it doesn't stop doing that. Stopped"; break; }
  elif [ "$stuck" != 0 ]; then log "$(date -u +%H:%M:%S) it has recovered"; stuck=0
  fi
  sleep 1
done
docker inspect geymem-server > "$out/server.json"
docker logs geymem-watch > "$out/memory.txt" 2>&1
docker logs geymem-files > "$out/files.txt" 2>&1
docker logs geymem-stats > "$out/stats.txt" 2>&1
docker logs geymem-server > "$out/server.log" 2>&1
[ -z "${STALL:-}" ] || docker logs geymem-fine > "$out/fine.txt" 2>&1
docker logs geymem-clients 2>&1 | tee "$out/clients.txt"
log "clients: exit $(docker inspect -f '{{.State.ExitCode}}' geymem-clients)"
log "locked in memory: ${locked:-not read}"
log "$(docker inspect -f 'server: {{.State.Status}}, exit {{.State.ExitCode}}, OOMKilled {{.State.OOMKilled}}, health {{.State.Health.Status}}, failed in a row {{.State.Health.FailingStreak}}' geymem-server)"
./steps.ts "$out" | tee -a "$out/about.txt"
echo "$out"
