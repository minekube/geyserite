#!/bin/sh
# Runs in a small container next to the server: writes its memory once per second, in kB, until it is gone.
# The image of the server has no shell, so its cgroup is read from the one of the host.
dir=$(find /cg -maxdepth 6 -type d -name "*$1*" | head -1)
[ -n "$dir" ] || { echo "no cgroup for $1" >&2; exit 1; }
echo "time current peak anon file kernel sock mapped inactive_file major_faults refaults at_limit oom_kill cpu_ms throttled"
while [ -r "$dir/memory.stat" ]; do
  cat "$dir/memory.current" "$dir/memory.peak" "$dir/memory.stat" "$dir/memory.events" "$dir/cpu.stat" 2>/dev/null | awk -v t="$(date +%s)" '
    NF == 1 { n++; if (n == 1) current = $1; else peak = $1; next }
    { v[$1] = $2 }
    END { if (n < 2 || !("cpu" "" in v || "usage_usec" in v)) exit
      printf "%d %d %d %d %d %d %d %d %d %d %d %d %d %d %d\n", t, current/1024, peak/1024, v["anon"]/1024, v["file"]/1024,
        v["kernel"]/1024, v["sock"]/1024, v["file_mapped"]/1024, v["inactive_file"]/1024, v["pgmajfault"],
        v["workingset_refault_file"], v["max"], v["oom_kill"], v["usage_usec"]/1000, v["nr_throttled"] }'
  sleep 1
done
