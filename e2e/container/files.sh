#!/bin/sh
# Runs in geymem:tools (Debian with iproute2) with the processes and the network of the server:
#   --pid container:geymem-server --network container:geymem-server --cap-add SYS_PTRACE
# One line per time: how much of which file is in memory, and what the kernel has for the process, all in kB.
#   program     the program file in the page cache, mapped: what the process itself uses of it and of the libraries
#   kernel_calc what a kernel that counts it would add to the limit, calculated: page tables, 16 kB of stack for each
#               thread, buffers of the sockets as `ss -m` shows them, and 4 kB for each open file (socket, inode, epoll)
#   udp_read .. tcp_write   which of the buffers that is, in kB: read = arrived and not fetched by the server yet (r, bl),
#               write = handed over and not gone yet (t, w). What is reserved in advance (f, o) is only in `buffers`
#   store, store_cached   the file without a name for rarely used data (agent/chunk-file): its size, and what of it is in memory.
#                        It is the largest one without a name, above 1 MB. The languages have one of 0.6 MB
#   disk_read   what the process has read from the disk so far, its own program included
#   code, code_locked   of the program only what it runs, without its tables: how much is there, and how much of that has to stay (mlock)
#   sh files.sh <seconds> [seconds between two lines]
root=/proc/1/root; end=$(($(date +%s) + $1))
kb() { fincore --bytes --noheadings --output RES "$@" 2>/dev/null | awk '{ s += $1 } END { printf "%d", s / 1024 }'; }
echo "time program mapped libraries data anon pagetables threads files sockets buffers kernel_calc store store_cached disk_read udp_read udp_write tcp_read tcp_write code code_locked"
while [ $(date +%s) -lt $end ] && [ -r /proc/1/status ]; do
  set -- $(awk '/^RssAnon/ { a = $2 } /^RssFile/ { m = $2 } /^VmPTE/ { p = $2 } /^Threads/ { t = $2 } END { print a, m, p, t }' /proc/1/status) "$2"
  [ $# -ge 4 ] || break
  files=$(ls /proc/1/fd | wc -l)
  # skmem:(r<read>,rb<limit>,t<sent>,tb<limit>,f<reserved>,w<queued>,o<options>,bl<backlog>,d<dropped>)
  buffers=$(ss -tuamnH | grep -o 'skmem:([^)]*' | awk -F'[(,]' '{ for (i = 2; i <= NF; i++) if ($i ~ /^(r|t|f|w|o|bl)[0-9]/) { sub(/^[a-z]+/, "", $i); s += $i } } END { printf "%d", s / 1024 }')
  split=$(ss -tuamnHO | awk '{ k = $1; if (match($0, /skmem:\([^)]*/)) { n = split(substr($0, RSTART + 7, RLENGTH - 7), part, ","); for (i = 1; i <= n; i++) { name = part[i]; sub(/[0-9]+$/, "", name); value = substr(part[i], length(name) + 1); if (name == "r" || name == "bl") read[k] += value; if (name == "t" || name == "w") write[k] += value } } } END { printf "%d %d %d %d", read["udp"] / 1024, write["udp"] / 1024, read["tcp"] / 1024, write["tcp"] / 1024 }')
  store=$(for fd in /proc/1/fd/*; do case $(readlink $fd) in (*deleted*) echo "$(stat -L -c %s $fd) $fd";; esac; done | sort -rn | awk '$1 > 1000000 { print $2; exit }')
  echo "$(date +%s) $(kb $root/usr/local/bin/geyserite) $2 $(kb $root/lib/*-linux-gnu/*.so* $root/lib/ld-linux* $root/usr/lib/*-linux-gnu/*.so*) $(find $root/data -type f -exec fincore --bytes --noheadings --output RES {} + | awk '{ s += $1 } END { printf "%d", s / 1024 }') $1 $3 $4 $files $(ls -l /proc/1/fd | grep -c socket) $buffers $(($3 + $4 * 16 + $buffers + $files * 4)) $([ -n "$store" ] && echo $(($(stat -L -c %b $store) / 2)) $(kb $store) || echo 0 0) $(awk '/^read_bytes/ { printf "%d", $2 / 1024 }' /proc/1/io) $split $(awk '$1 ~ /-/ && NF >= 5 { code = $2 ~ /x/ && $6 ~ /geyserite$/ } code && $1 == "Rss:" { r += $2 } code && $1 == "Locked:" { l += $2 } END { printf "%d %d", r, l }' /proc/1/smaps)"
  sleep "${5:-1}"
  set -- x "${5:-1}"
done
