#!/bin/bash
# Script to capture packets from Java Geyser for golden file generation
#
# This captures all 4 directions:
# - C→P: Bedrock client → Geyser
# - P→C: Geyser → Bedrock client
# - P→S: Geyser → Java server
# - S→P: Java server → Geyser

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(dirname "$SCRIPT_DIR")"

# Paths
PAPER_DIR="$ROOT_DIR/minecraft-server"
GEYSER_JAR="$ROOT_DIR/upstream/GeyserMC/Geyser/bootstrap/standalone/build/libs/Geyser-Standalone.jar"
AGENT_JAR="$ROOT_DIR/upstream/java-instrumentation/build/libs/geyser-packet-capture-1.0.0.jar"
CAPTURE_DIR="$ROOT_DIR/captures/java-geyser-raw"

# Ports
PAPER_PORT=25565
GEYSER_BEDROCK_PORT=19133

echo "=== Java Geyser Packet Capture ==="
echo ""
echo "This will:"
echo "  1. Start Paper server on port $PAPER_PORT"
echo "  2. Start Java Geyser on port $GEYSER_BEDROCK_PORT with packet capture"
echo "  3. Wait for you to connect with iOS client"
echo "  4. Save capture to $CAPTURE_DIR"
echo ""

# Create capture directory
mkdir -p "$CAPTURE_DIR"

# Check if Paper is already running
if pgrep -f "paper.*jar" > /dev/null; then
    echo "[INFO] Paper server appears to be running"
else
    echo "[INFO] Starting Paper server..."
    cd "$PAPER_DIR"
    java -Xms1G -Xmx2G -jar paper*.jar --nogui &
    PAPER_PID=$!
    echo "[INFO] Paper PID: $PAPER_PID"
    echo "[INFO] Waiting for Paper to start (30 seconds)..."
    sleep 30
fi

# Start Java Geyser with agent
echo ""
echo "[INFO] Starting Java Geyser with packet capture agent..."
echo "[INFO] Bedrock port: $GEYSER_BEDROCK_PORT"
echo "[INFO] Java backend: localhost:$PAPER_PORT"
echo ""

cd "$ROOT_DIR"

# Check if Geyser config exists and update port
GEYSER_CONFIG="$ROOT_DIR/config-java-geyser.yml"
if [ ! -f "$GEYSER_CONFIG" ]; then
    cat > "$GEYSER_CONFIG" << EOF
bedrock:
  address: 0.0.0.0
  port: $GEYSER_BEDROCK_PORT
  clone-remote-port: false
  motd1: "Java Geyser (Recording)"
  motd2: "Packet Capture Mode"

remote:
  address: localhost
  port: $PAPER_PORT
  auth-type: offline

floodgate:
  enabled: false

command-suggestions: true
passthrough-motd: false
passthrough-player-counts: false
legacy-ping-passthrough: false
ping-passthrough-interval: 3
forward-player-ping: false
max-players: 20
debug-mode: true

show-cooldown: false
show-coordinates: true
disable-bedrock-scaffolding: false
emote-offhand-workaround: disabled

cache-images: 0
allow-custom-skulls: true
max-visible-custom-skulls: 128
custom-skull-render-distance: 32
add-non-bedrock-items: true
above-bedrock-nether-building: false
force-resource-packs: true

xbox-achievements-enabled: false
EOF
fi

echo "[INFO] Running: java -javaagent:$AGENT_JAR=$CAPTURE_DIR -jar $GEYSER_JAR -c $GEYSER_CONFIG"
echo ""
echo "=============================================="
echo " NOW CONNECT WITH YOUR IPHONE TO PORT $GEYSER_BEDROCK_PORT"
echo "=============================================="
echo ""
echo "Press Ctrl+C when done to stop and save capture"
echo ""

java -javaagent:"$AGENT_JAR"="$CAPTURE_DIR" -jar "$GEYSER_JAR" -c "$GEYSER_CONFIG"

echo ""
echo "[INFO] Capture session ended"
echo "[INFO] Captures saved to: $CAPTURE_DIR"
ls -la "$CAPTURE_DIR"/*.jsonl 2>/dev/null | tail -5
