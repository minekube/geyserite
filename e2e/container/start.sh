#!/bin/bash
# Only the start, without players:   start.sh <limit> <rounds> <image> [image...]     The images take turns. 25 s each, with an empty volume.
# What the server read again and from the disk, and how often it had to wait for that.
set -u; limit=$1 rounds=$2; shift 2
others() { docker ps --format '{{.Names}}' --filter name=geybench- --filter name=hunt- | tr '\n' ' '; }
[ -z "$(docker ps -aq --filter label=geymem=run)" ] || { echo "a run is going on already"; exit 1; }
stop() { docker stop -t 1 geymem-server >/dev/null 2>&1; docker container prune -f --filter label=geymem=run >/dev/null; docker volume prune -af --filter label=geymem=run >/dev/null; }
trap stop EXIT
printf '%-16s %10s %10s %10s %9s %9s %9s  %s\n' image refaults major_f. disk_MB anon_MB file_MB cpu_ms state
for round in $(seq "$rounds"); do for image in "$@"; do
  while [ -n "$(others)" ]; do sleep 3; done
  docker volume create --label geymem=run geymem-start >/dev/null
  id=$(docker run -d --label geymem=run --name geymem-server --memory "$limit" --memory-swap "$limit" --cpus 2 --read-only --cap-drop ALL -v geymem-start:/data \
    -e GEYSER_JAVA_ADDRESS=127.0.0.1 -e GEYSER_JAVA_AUTH_TYPE=offline -e GEYSER_BEDROCK_TRANSPORT=both -e GEYSER_BEDROCK_WEBRTC_PORT=19133 -e GEYSER_STUN_SERVERS= ${SERVER_ENV:-} "$image")
  sleep 25
  docker run --rm --label geymem=check --cgroupns host -v /sys/fs/cgroup:/cg:ro rancher/mirrored-library-busybox:1.37.0 sh -c 'd=$(find /cg -maxdepth 6 -type d -name "*'"$id"'*" | head -1)
    cat $d/memory.stat $d/cpu.stat; tr " " "\n" < $d/io.stat | grep rbytes | cut -d= -f2 | sort -rn | head -1 | sed "s/^/rbytes /"' |
    awk -v image="$image" -v state="$(docker inspect -f '{{.State.Status}} {{.State.Health.Status}}' geymem-server)" '{ v[$1] = $2 }
      END { printf "%-16s %10d %10d %10.1f %9.1f %9.1f %9d  %s\n", image, v["workingset_refault_file"], v["pgmajfault"], v["rbytes"] / 1e6, v["anon"] / 1e6, v["file"] / 1e6, v["usage_usec"] / 1000, state }'
  stop
done; done
