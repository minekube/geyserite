#!/bin/bash
# Runs in geymem:tools with the network of the server (--network container:geymem-server), which needs GEYSER_PROFILING_PORT=6060.
# One line per time from its /stats: what it says about itself. Each call starts the longest tick anew, so nobody else may ask.
#   allocated     MB the program has asked for and not given back, without what the allocator keeps
#   tick_avg, tick_max    ms since the line before; a tick has 50 ms
#   to_clients, to_servers    packets that wait
#   stats.sh <seconds> [seconds between two lines]
end=$((SECONDS + $1))
echo "time allocated chunks chunks_mb chunk_file_mb sessions to_clients to_servers tick_avg tick_max answer_ms"
while [ $SECONDS -lt $end ]; do
  start=$(date +%s%3N)
  text=$(timeout 20 bash -c 'exec 3<>/dev/tcp/127.0.0.1/6060 && printf "GET /stats HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n" >&3 && cat <&3' 2>/dev/null)
  [ -n "$text" ] && awk -v time=$((start / 1000)) -v took=$(($(date +%s%3N) - start)) '
    /^Allocated:/ { a = $2 * 1.048576 } /^Sessions:/ { s = $2 } /^Cached chunks:/ { c = $3 + 0; m = $4 * 1.048576; f = $8 * 1.048576 }
    /waiting for clients/ { q = $5 } /waiting for servers/ { r = $5 } /^Tick/ { sub(/.*time: /, ""); t = $1; x = $5 }
    END { printf "%d %.1f %d %.1f %.1f %d %d %d %s %s %d\n", time, a, c, m, f, s, q, r, t, x, took }' <<< "$text"
  sleep "${2:-5}"
done
