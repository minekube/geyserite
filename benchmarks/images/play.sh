#!/bin/bash
# Lets the players join as soon as the proxy answers to a ping of RakNet, and writes down when that was. The harness
# prepares everything before, so that the proxy gets no time for free.
#   play.sh <address of the proxy> <arguments of the harness>
proxy=$1; shift
ping='\x01\0\0\0\0\0\0\0\0\0\xff\xff\0\xfe\xfe\xfe\xfe\xfd\xfd\xfd\xfd\x12\x34\x56\x78\0\0\0\0\0\0\0\x01'
{
  until { exec 3<>"/dev/udp/$proxy/19132" && printf "$ping" >&3 && read -r -t 0.05 -N 1 _ <&3; } 2>/dev/null; do sleep 0.01; done
  echo "ready $(date +%s%3N)" >&2
  echo
} | /harness --proxy "$proxy:19132" --java-port 25565 --waits yes --answers at-once "$@"
