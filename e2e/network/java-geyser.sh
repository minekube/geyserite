#!/bin/sh
# Lets the scenarios play with the original, to see what it does in the same place:
# GEYSER_JAR=<Geyser-Standalone.jar> GEYSERITE_BIN=e2e/network/java-geyser.sh
# It finds nobody but this computer, so it can not talk to Mojang or GeyserMC about the players.
hosts=$(mktemp) && echo "127.0.0.1 localhost" > "$hosts"
exec java -Xmx700m -Dterminal.ansi=false -Djdk.net.hosts.file="$hosts" -DGeyser.RakRateLimitingDisabled=true -jar "$GEYSER_JAR" --nogui "$@"
