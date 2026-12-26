#!/bin/bash
# Waits until the proxy answers to a ping of RakNet, writes down when that was, and lets the players join.
#   play.sh <address of the proxy> <arguments of the harness>
ping='\x01\0\0\0\0\0\0\0\0\0\xff\xff\0\xfe\xfe\xfe\xfe\xfd\xfd\xfd\xfd\x12\x34\x56\x78\0\0\0\0\0\0\0\x01'
until { exec 3<>"/dev/udp/$1/19132" && printf "$ping" >&3 && read -r -t 0.05 -N 1 _ <&3; } 2>/dev/null; do sleep 0.01; done
echo "ready $(date +%s%3N)"
proxy=$1; shift
exec /harness --proxy "$proxy:19132" --java-port 25565 "$@"
