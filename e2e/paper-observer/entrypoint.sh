#!/usr/bin/env sh
set -eu

mkdir -p /data/plugins
cp /opt/geyserite-e2e/plugins/geyserite-e2e-observer.jar /data/plugins/geyserite-e2e-observer.jar
if [ "${E2E_FLOODGATE:-false}" = true ]; then
  cp /opt/geyserite-e2e/plugins/floodgate-spigot.jar /data/plugins/floodgate-spigot.jar
fi

cat > /data/eula.txt <<'EOF'
eula=true
EOF
cat > /data/server.properties <<'EOF'
online-mode=false
enforce-secure-profile=false
white-list=false
motd=Geyserite synthetic E2E
max-players=4
spawn-protection=0
view-distance=4
simulation-distance=4
generate-structures=false
EOF

exec java -Xms1G -Xmx1G -jar /opt/geyserite-e2e/paper.jar --nogui
