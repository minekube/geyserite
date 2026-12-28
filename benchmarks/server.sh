#!/bin/sh
# Measures on a fresh Debian or Ubuntu, such as a rented one, as a service: it survives a lost connection, and goes on by itself
# after an interruption or a restart of the machine. Needs root, and nothing of it can be reached from outside.
#   benchmarks/server.sh "Hetzner CCX43, 16 dedicated vCPUs (AMD EPYC-Milan), a shared host" [options of compare.sh]
#   journalctl -fu geybench          how far it is
#   systemctl disable --now geybench ends it
set -eu
cd "$(dirname "$0")"
machine=$1
shift
export DEBIAN_FRONTEND=noninteractive
command -v docker >/dev/null || { apt-get update -qq && apt-get install -y -qq docker.io docker-buildx docker-compose-v2 >/dev/null; }
command -v unzip git curl >/dev/null || apt-get install -y -qq unzip git curl >/dev/null
command -v bun >/dev/null || { curl -fsSL https://bun.sh/install | bash -s bun-v1.4.4 && ln -sf ~/.bun/bin/bun /usr/local/bin/bun; }
# Only this service uses the names that begin with geybench-, so what is there when it starts is left over
cat > /etc/systemd/system/geybench.service <<UNIT
[Unit]
Description=Compares Geyserite, Geyser and geyserlite
After=docker.service
Requires=docker.service
StartLimitIntervalSec=0
[Service]
Environment=HOME=$HOME
ExecStartPre=/bin/sh -c 'docker ps -aq --filter name=geybench- | xargs -r docker rm -f -v; docker network rm geybench || true'
ExecStart=$PWD/compare.sh --jobs $(nproc) --machine "$machine" $*
Restart=on-failure
RestartSec=20
TimeoutStopSec=120
[Install]
WantedBy=multi-user.target
UNIT
systemctl daemon-reload
systemctl enable --now geybench
echo "It runs: journalctl -fu geybench"
