#!/bin/sh
# Lets the scenarios play with the original, to see what it does in the same place:
# GEYSER_JAR=<Geyser-Standalone.jar> GEYSERITE_BIN=e2e/network/java-geyser.sh
# Runs in the directory of the proxy, which is only for the tests.

# It finds nobody but this computer and the public keys of Microsoft, without which nobody can log in.
# So it can not talk to Mojang or GeyserMC about the players.
echo "127.0.0.1 localhost" > hosts
for host in client.discovery.minecraft-services.net authorization.franchise.minecraft-services.net; do
  echo "$(dig +short "$host" A | tail -n 1) $host" >> hosts
done
# The scenarios read the log, so it must not have colors
cat > log4j2.xml <<'XML'
<Configuration status="WARN">
  <Appenders>
    <Console name="Console"><PatternLayout pattern="[%d{HH:mm:ss} %level] %minecraftFormatting{%msg}{strip}%n"/></Console>
  </Appenders>
  <Loggers><Root level="INFO"><AppenderRef ref="Console"/></Root></Loggers>
</Configuration>
XML
exec java -Xmx700m -Dlog4j2.configurationFile=log4j2.xml -Djdk.net.hosts.file=hosts \
  -DGeyser.RakRateLimitingDisabled=true -jar "$GEYSER_JAR" --nogui "$@"
