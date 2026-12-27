#!/bin/bash
# In geymem:tools beside the server (its network, /cg = the cgroups of the host): five times a second what the server has, in kB.
#   current file anon    from its cgroup
#   sock_*               what the kernel holds in the sockets, as it would count it for the limit: arrived and not read (r), sent and not
#                        gone (w, only TCP), and reserved in advance (f). OrbStack doesn't count it
#   udp_*                datagrams since the start: dropped at the sockets that are open now (d), received, sent, and lost as the buffer was full
dir=$(find /cg -maxdepth 6 -type d -name "*$1*" | head -1); exec 9<> <(:)
echo "time_ms current file anon sock_tcp_read sock_tcp_write sock_udp_read sock_reserved udp_dropped udp_in udp_out udp_no_room"
while read -r current < "$dir/memory.current" 2>/dev/null; do
  file= anon=
  while read -r name value; do case $name in (anon) anon=$value;; (file) file=$value; break;; esac; done < "$dir/memory.stat"
  t=${EPOCHREALTIME/[.,]/}
  udp=$(awk '$1 == "Udp:" && $2 ~ /^[0-9]/ { print $2, $5, $6 }' /proc/net/snmp)
  ss -tuanmHO | awk -v line="${t%???} $((current / 1024)) $((file / 1024)) $((anon / 1024))" -v udp="$udp" '
    { k = substr($1, 1, 3); if (!match($0, /skmem:\([^)]*/)) next; n = split(substr($0, RSTART + 7, RLENGTH - 7), part, ",")
      for (i = 1; i <= n; i++) { name = part[i]; sub(/[0-9]+$/, "", name); x = substr(part[i], length(name) + 1) + 0; v[k name] += x > 2147483648 ? 0 : x } }
    END { printf "%s %d %d %d %d %d %s\n", line, v["tcpr"] / 1024, v["tcpw"] / 1024, v["udpr"] / 1024, (v["tcpf"] + v["udpf"]) / 1024, v["udpd"], udp }'
  read -t 0.15 -u 9 _
done 2>/dev/null
