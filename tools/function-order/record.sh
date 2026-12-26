#!/bin/bash
# record.sh <program> <harness> <chunks> <sources> <folder> [raknet|nethernet]
# Records which code of a Linux build runs: during the start, while six clients play, and in the health check.
#   program   the binary of Geyserite, with its symbols
#   harness   the binary of the test `memory` of geyserite-test-harness
#   chunks    a folder with region files, `sources` is the repository that the harness was built from
# Writes start.txt, play.txt, health.txt (addresses) and base.txt into the folder. Needs Docker, and about two minutes.
set -euo pipefail
program=$(realpath "$1") harness=$(realpath "$2") chunks=$(realpath "$3") sources=$(realpath "$4") out=$5 transport=${6:-raknet}
mkdir -p "$out"; image=function-order-qemu network=function-order server=function-order-server
docker image inspect $image >/dev/null 2>&1 || docker build -q -t $image - >/dev/null <<'FILE'
FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c
RUN apt-get update -qq && apt-get install -y -qq qemu-user >/dev/null
FILE
docker network create $network >/dev/null 2>&1 || true
trap 'docker rm -f $server >/dev/null 2>&1; docker network rm $network >/dev/null 2>&1 || true' EXIT
docker run -d --name $server --network $network --cpus 2 --memory 3g -v "$program":/geyserite:ro -w /data \
  -e GEYSER_JAVA_ADDRESS=function-order-clients -e GEYSER_JAVA_PORT=25565 -e GEYSER_JAVA_AUTH_TYPE=offline -e GEYSER_BEDROCK_TRANSPORT=both \
  -e GEYSER_BEDROCK_WEBRTC_PORT=19133 -e GEYSER_ADVANCED_BEDROCK_VALIDATE_BEDROCK_LOGIN=false -e GEYSER_RAK_RATE_LIMITING_DISABLED=true \
  -e GEYSER_STUN_SERVERS= $image sh -c 'exec qemu-$(uname -m) -d in_asm -D /tmp/code.log /geyserite' >/dev/null
# Not `docker logs | grep -q`: that ends first, and with pipefail the broken pipe counts as a failure
started() { [[ $(docker logs $server 2>&1) == *"Done ("* ]]; }
for _ in $(seq 120); do started && break; sleep 0.5; done
started || { docker logs $server >&2; exit 1; }
# qemu logs each block of instructions the first time it runs, so everything behind this place is new since the start
docker exec $server sh -c 'wc -c < /tmp/code.log > /tmp/start'
docker run --rm --name function-order-clients --network $network --cpus 1 --memory 2g -v "$harness":/harness:ro -v "$chunks":/chunks:ro -v "$sources":/build:ro \
  $image timeout 100 /harness --proxy $server:19132 --java-port 25565 --players 6 --worlds 2 --mobs 120 --seconds 25 --rest 3 \
  --transport "$transport" --walk yes --chunks /chunks
docker exec $server sh -c '
  size=$(cat /tmp/start); addresses() { grep -o "^0x[0-9a-f]*" | sort -u; }
  head -c "$size" /tmp/code.log | addresses > /tmp/start.txt; tail -c +"$size" /tmp/code.log | addresses > /tmp/play.txt
  grep -m1 " /geyserite" /proc/1/maps | cut -d- -f1 > /tmp/base.txt
  qemu-$(uname -m) -d in_asm -D /tmp/health.log /geyserite --health; addresses < /tmp/health.log > /tmp/health.txt'
for file in start play health base; do docker cp $server:/tmp/$file.txt "$out/" >/dev/null; done
wc -l "$out"/*.txt
