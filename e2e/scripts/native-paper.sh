#!/bin/bash
# Native Paper server setup for e2e tests (no Docker needed)
# Uses /tmp for minimal disk footprint

set -e

PAPER_VERSION="1.21.11"
PAPER_BUILD="69"  # Latest stable build for protocol 774
PAPER_JAR="paper-${PAPER_VERSION}-${PAPER_BUILD}.jar"
PAPER_URL="https://api.papermc.io/v2/projects/paper/versions/${PAPER_VERSION}/builds/${PAPER_BUILD}/downloads/${PAPER_JAR}"

# Use /tmp for everything (cleared on reboot, disk-saving)
SERVER_DIR="/tmp/geyserite-e2e-paper"
PAPER_PATH="$SERVER_DIR/$PAPER_JAR"
PID_FILE="$SERVER_DIR/paper.pid"

# Commands
CMD_START="start"
CMD_STOP="stop"
CMD_STATUS="status"
CMD_CLEAN="clean"

usage() {
    echo "Usage: $0 {start|stop|status|clean}"
    echo "  start  - Download and start Paper server"
    echo "  stop   - Stop running Paper server"
    echo "  status - Check if Paper is running"
    echo "  clean  - Remove server directory"
    exit 1
}

ensure_java() {
    if ! command -v java &> /dev/null; then
        echo "Error: Java not found. Install Java 21+ to run Paper."
        exit 1
    fi
}

download_paper() {
    if [ -f "$PAPER_PATH" ]; then
        echo "Paper jar already exists: $PAPER_PATH"
        return 0
    fi

    echo "Downloading Paper $PAPER_VERSION build $PAPER_BUILD..."
    mkdir -p "$SERVER_DIR"
    curl -L -o "$PAPER_PATH" "$PAPER_URL"

    if [ ! -f "$PAPER_PATH" ]; then
        echo "Error: Failed to download Paper"
        exit 1
    fi

    echo "Downloaded: $PAPER_PATH ($(du -h "$PAPER_PATH" | cut -f1))"
}

setup_server() {
    cd "$SERVER_DIR"

    # Accept EULA
    echo "eula=true" > eula.txt

    # Minimal server.properties for testing
    cat > server.properties <<EOF
# Minimal Paper server for Geyserite e2e tests
online-mode=false
server-port=25565
max-players=10
view-distance=4
simulation-distance=4
motd=Geyserite E2E Test Server
level-name=world
gamemode=survival
difficulty=peaceful
spawn-protection=0
enable-command-block=false
spawn-monsters=false
spawn-animals=false
spawn-npcs=false
pvp=false
generate-structures=false
# Performance optimizations
network-compression-threshold=512
max-tick-time=-1
EOF

    # Minimal bukkit.yml
    cat > bukkit.yml <<EOF
settings:
  allow-end: false
  warn-on-overload: false
  shutdown-message: Server closed
spawn-limits:
  monsters: 0
  animals: 0
  water-animals: 0
  water-ambient: 0
  water-underground-creature: 0
  axolotls: 0
  ambient: 0
chunk-gc:
  period-in-ticks: 400
ticks-per:
  animal-spawns: 400
  monster-spawns: 1
  water-spawns: 1
  water-ambient-spawns: 1
  water-underground-creature-spawns: 1
  axolotl-spawns: 1
  ambient-spawns: 1
EOF

    # Minimal spigot.yml
    cat > spigot.yml <<EOF
settings:
  save-user-cache-on-stop-only: true
  moved-too-quickly-multiplier: 10.0
  timeout-time: 60
  restart-on-crash: false
  bungeecord: false
  sample-count: 12
world-settings:
  default:
    entity-activation-range:
      animals: 16
      monsters: 16
      raiders: 16
      misc: 8
      water: 8
      villagers: 16
      flying-monsters: 16
    mob-spawn-range: 4
    view-distance: 4
EOF

    # Paper config for minimal resource usage
    mkdir -p config
    cat > config/paper-global.yml <<EOF
# Minimal Paper config for testing
verbose: false
chunk-loading-advanced:
  auto-config-send-distance: true
chunk-loading-basic:
  player-max-concurrent-loads: 4.0
  player-max-chunk-load-rate: 100.0
packet-limiter:
  all-packets:
    interval: 7.0
    max-packet-rate: 500.0
timings:
  enabled: false
watchdog:
  early-warning-delay: 10000
  early-warning-every: 5000
EOF

    cat > config/paper-world-defaults.yml <<EOF
# Minimal world config
chunks:
  auto-save-interval: -1
  prevent-moving-into-unloaded-chunks: true
entities:
  spawning:
    spawn-limits:
      ambient: 0
      axolotls: 0
      creature: 0
      monster: 0
      underground_water_creature: 0
      water_ambient: 0
      water_creature: 0
  behavior:
    baby-zombie-movement-modifier: 0.5
    disable-chest-cat-detection: true
    disable-creeper-lingering-effect: true
    spawner-nerfed-mobs-should-jump: false
environment:
  disable-teleportation-suffocation-check: true
  optimize-explosions: true
feature-seeds:
  generate-random-seeds-for-all: true
EOF

    echo "Server configuration complete"
}

start_server() {
    if is_running; then
        echo "Paper server is already running (PID: $(cat "$PID_FILE"))"
        return 0
    fi

    ensure_java
    download_paper
    setup_server

    cd "$SERVER_DIR"

    echo "Starting Paper server..."
    # Run with minimal memory and headless mode
    java -Xms512M -Xmx1G \
        -XX:+UseG1GC \
        -XX:+ParallelRefProcEnabled \
        -XX:MaxGCPauseMillis=200 \
        -XX:+UnlockExperimentalVMOptions \
        -XX:+DisableExplicitGC \
        -XX:G1HeapRegionSize=32M \
        -Dcom.mojang.eula.agree=true \
        -DIReallyKnowWhatIAmDoingISwear \
        -jar "$PAPER_JAR" \
        --nogui \
        > "$SERVER_DIR/server.log" 2>&1 &

    local pid=$!
    echo $pid > "$PID_FILE"

    echo "Paper server starting (PID: $pid)"
    echo "Waiting for server to be ready..."

    # Wait for "Done" message in logs
    local timeout=120
    local elapsed=0
    while [ $elapsed -lt $timeout ]; do
        if grep -q "Done" "$SERVER_DIR/server.log" 2>/dev/null; then
            echo "Paper server is ready!"
            return 0
        fi
        sleep 1
        elapsed=$((elapsed + 1))
    done

    echo "Warning: Server may not be fully ready yet. Check logs:"
    echo "  tail -f $SERVER_DIR/server.log"
}

stop_server() {
    if [ ! -f "$PID_FILE" ]; then
        echo "No PID file found"
        return 0
    fi

    local pid=$(cat "$PID_FILE")
    if ! kill -0 "$pid" 2>/dev/null; then
        echo "Process $pid is not running"
        rm -f "$PID_FILE"
        return 0
    fi

    echo "Stopping Paper server (PID: $pid)..."
    kill "$pid" 2>/dev/null || true

    # Wait for graceful shutdown
    local timeout=30
    local elapsed=0
    while kill -0 "$pid" 2>/dev/null && [ $elapsed -lt $timeout ]; do
        sleep 1
        elapsed=$((elapsed + 1))
    done

    # Force kill if still running
    if kill -0 "$pid" 2>/dev/null; then
        echo "Force killing server..."
        kill -9 "$pid" 2>/dev/null || true
    fi

    rm -f "$PID_FILE"
    echo "Paper server stopped"
}

is_running() {
    [ -f "$PID_FILE" ] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null
}

status_server() {
    if is_running; then
        echo "Paper server is running (PID: $(cat "$PID_FILE"))"
        echo "Server directory: $SERVER_DIR"
        echo "Disk usage: $(du -sh "$SERVER_DIR" 2>/dev/null | cut -f1)"
        return 0
    else
        echo "Paper server is not running"
        return 1
    fi
}

clean_server() {
    if is_running; then
        echo "Stopping server before cleanup..."
        stop_server
    fi

    if [ -d "$SERVER_DIR" ]; then
        echo "Removing server directory: $SERVER_DIR"
        rm -rf "$SERVER_DIR"
        echo "Cleanup complete"
    else
        echo "Server directory does not exist"
    fi
}

# Main command dispatch
case "${1:-}" in
    $CMD_START)
        start_server
        ;;
    $CMD_STOP)
        stop_server
        ;;
    $CMD_STATUS)
        status_server
        ;;
    $CMD_CLEAN)
        clean_server
        ;;
    *)
        usage
        ;;
esac
