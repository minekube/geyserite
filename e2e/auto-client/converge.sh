#!/bin/bash
# Convergence loop for automated Bedrock testing.
#
# Starts Geyserite, connects a programmatic Bedrock client, captures
# structured diagnosis output. Designed to be called repeatedly by the
# agent — each invocation runs ONE iteration (start → connect → diagnose).
#
# Exit codes:
#   0 = SUCCESS (client fully joined Geyserite)
#   1 = BUILD_FAIL (cargo check failed — agent must fix compilation)
#   2 = NEEDS_FIX (client connected but failed — diagnosis printed to stdout)
#   3 = SETUP_ERROR (missing dependencies, Paper not running, etc.)
#
# Usage:
#   bash e2e/auto-client/converge.sh [--skip-build] [--timeout MS] [--docker|--paper|--mock]
#
# Options:
#   --mock        Use mock Java server (npm-only, no Paper/Docker/Java server needed)
#   --paper       Download and start Paper server automatically (no Docker needed)
#   --docker      Start Paper server via Docker Compose (auto-managed)
#   --skip-build  Skip cargo check
#   --timeout MS  Client connection timeout in milliseconds (default: 30000)
#   --reset-world Delete Paper world directory before starting (fresh terrain)
#   --interact    Run interact-test.ts instead of connect.ts (dig, pickup, walk, place)
#
# The agent should:
#   1. Run this script
#   2. If exit 2: read diagnosis, fix the identified packet handler
#   3. Run again — should get one packet further
#   4. Repeat until exit 0

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
E2E_DIR="$PROJECT_ROOT/e2e"
GEYSERITE_PORT=19132
PAPER_PORT=25565
CONNECT_TIMEOUT=30000
SKIP_BUILD=false
USE_DOCKER=false
USE_PAPER=false
USE_MOCK=false
RESET_WORLD=false
USE_INTERACT=false
MOCK_SERVER_PID=""
RESULT_LOG="$SCRIPT_DIR/convergence.log"

# Parse args
while [[ $# -gt 0 ]]; do
  case $1 in
    --skip-build) SKIP_BUILD=true; shift ;;
    --timeout) CONNECT_TIMEOUT="$2"; shift 2 ;;
    --docker) USE_DOCKER=true; shift ;;
    --paper) USE_PAPER=true; shift ;;
    --mock) USE_MOCK=true; shift ;;
    --reset-world) RESET_WORLD=true; shift ;;
    --interact) USE_INTERACT=true; shift ;;
    *) echo "Unknown arg: $1"; exit 3 ;;
  esac
done

# Ensure dependencies are installed
if [ ! -d "$SCRIPT_DIR/node_modules" ]; then
  echo "Installing auto-client dependencies..."
  cd "$SCRIPT_DIR" && npm install
  cd "$PROJECT_ROOT"
fi

# --- Paper server management ---

compose() {
  docker compose -f "$E2E_DIR/docker-compose.yml" "$@"
}

paper_container() {
  compose ps -q paper
}

start_paper_docker() {
  echo "--- Starting Paper server via Docker Compose ---"

  if ! command -v docker &>/dev/null; then
    echo "ERROR: docker not found. Install Docker to use --docker mode."
    exit 3
  fi

  # Check if already running and healthy
  PAPER_CONTAINER="$(paper_container)"
  if [ -n "$PAPER_CONTAINER" ]; then
    HEALTH=$(docker inspect --format='{{.State.Health.Status}}' "$PAPER_CONTAINER" 2>/dev/null || echo "unknown")
    if [ "$HEALTH" = "healthy" ]; then
      echo "Paper server already running and healthy."
      return 0
    fi
  fi

  # Start Paper service
  compose up -d paper

  # Wait for health check to pass
  echo "Waiting for Paper server to become healthy (this may take up to 2 minutes on first run)..."
  WAIT_START=$(date +%s)
  while true; do
    PAPER_CONTAINER="$(paper_container)"
    HEALTH=$(docker inspect --format='{{.State.Health.Status}}' "$PAPER_CONTAINER" 2>/dev/null || echo "unknown")
    if [ "$HEALTH" = "healthy" ]; then
      echo "Paper server is healthy."
      return 0
    fi

    # Check if container died
    STATE=$(docker inspect --format='{{.State.Status}}' "$PAPER_CONTAINER" 2>/dev/null || echo "unknown")
    if [ "$STATE" = "exited" ] || [ "$STATE" = "dead" ]; then
      echo "ERROR: Paper container exited unexpectedly."
      echo "--- Container logs (last 30 lines) ---"
      compose logs --tail=30 paper
      exit 3
    fi

    NOW=$(date +%s)
    if (( NOW - WAIT_START > 180 )); then
      echo "ERROR: Paper server did not become healthy within 3 minutes."
      echo "--- Container logs (last 30 lines) ---"
      compose logs --tail=30 paper
      exit 3
    fi

    sleep 5
  done
}

start_mock_java() {
  echo "--- Starting mock Java server (npm-only, no Paper/Docker needed) ---"

  # Check if already running
  if nc -z 127.0.0.1 "$PAPER_PORT" 2>/dev/null; then
    echo "Something already running on port $PAPER_PORT — using it."
    return 0
  fi

  # Start mock server in background
  cd "$SCRIPT_DIR"
  npx tsx mock-java-server.ts --port "$PAPER_PORT" > "$SCRIPT_DIR/mock-java-stdout.log" 2>&1 &
  MOCK_SERVER_PID=$!
  cd "$PROJECT_ROOT"

  # Wait for it to start
  echo "Waiting for mock Java server to start on port $PAPER_PORT..."
  local WAIT_START
  WAIT_START=$(date +%s)
  while ! nc -z 127.0.0.1 "$PAPER_PORT" 2>/dev/null; do
    if ! kill -0 "$MOCK_SERVER_PID" 2>/dev/null; then
      echo "ERROR: Mock Java server exited unexpectedly."
      echo "--- stdout/stderr ---"
      tail -30 "$SCRIPT_DIR/mock-java-stdout.log" 2>/dev/null
      exit 3
    fi
    local NOW
    NOW=$(date +%s)
    if (( NOW - WAIT_START > 15 )); then
      echo "ERROR: Mock Java server did not start within 15 seconds."
      tail -30 "$SCRIPT_DIR/mock-java-stdout.log" 2>/dev/null
      exit 3
    fi
    sleep 1
  done

  echo "Mock Java server ready on port $PAPER_PORT (PID: $MOCK_SERVER_PID)."
}

start_paper_native() {
  echo "--- Starting Paper server (auto-download, no Docker) ---"

  # Check if already running
  if nc -z 127.0.0.1 "$PAPER_PORT" 2>/dev/null; then
    echo "Paper server already running on port $PAPER_PORT."
    return 0
  fi

  # Use paper-server.ts to download and start Paper
  cd "$SCRIPT_DIR"
  bun run paper-server.ts start --port "$PAPER_PORT" 2>&1
  cd "$PROJECT_ROOT"

  # Verify it's actually listening
  if ! nc -z 127.0.0.1 "$PAPER_PORT" 2>/dev/null; then
    echo "ERROR: Paper server failed to start on port $PAPER_PORT"
    exit 3
  fi

  echo "Paper server ready on port $PAPER_PORT."
}

# Auto-enable world reset for interact mode (terrain gets modified each run)
if [ "$USE_INTERACT" = true ] && [ "$RESET_WORLD" = false ]; then
  RESET_WORLD=true
fi

# Reset world if needed (must stop Paper first to flush memory)
if [ "$RESET_WORLD" = true ]; then
  echo "--- Resetting Paper world ---"
  # Stop Paper if running (either managed or external)
  cd "$SCRIPT_DIR"
  bun run paper-server.ts stop 2>&1 || true
  # Also kill any Paper process on the port not managed by PID file
  if nc -z 127.0.0.1 "$PAPER_PORT" 2>/dev/null; then
    echo "Killing external Paper process on port $PAPER_PORT..."
    lsof -ti :"$PAPER_PORT" | xargs kill 2>/dev/null || true
    sleep 3
  fi
  bun run paper-server.ts reset-world 2>&1
  cd "$PROJECT_ROOT"
fi

if [ "$USE_MOCK" = true ]; then
  start_mock_java
elif [ "$USE_PAPER" = true ]; then
  start_paper_native
elif [ "$USE_DOCKER" = true ]; then
  start_paper_docker
else
  # Check Paper server is already running
  if ! nc -z 127.0.0.1 "$PAPER_PORT" 2>/dev/null; then
    echo "ERROR: Paper server not running on port $PAPER_PORT"
    echo "Options:"
    echo "  1. Use --mock flag:   bash converge.sh --mock   (npm-only, no Paper/Docker)"
    echo "  2. Use --paper flag:  bash converge.sh --paper  (auto-download, needs Java 21)"
    echo "  3. Use --docker flag: bash converge.sh --docker (Docker Compose)"
    exit 3
  fi
fi

# Build check (unless skipped)
if [ "$SKIP_BUILD" = false ]; then
  echo "--- Checking compilation ---"
  if ! cargo check --workspace --manifest-path "$PROJECT_ROOT/Cargo.toml" 2>&1; then
    echo ""
    echo "=== COMPILE_FAIL ==="
    echo "Fix compilation errors before running the convergence loop."
    exit 1
  fi
  echo "--- Compilation OK ---"
fi

# Kill any existing Geyserite on port
if lsof -ti :"$GEYSERITE_PORT" >/dev/null 2>&1; then
  echo "Killing existing process on port $GEYSERITE_PORT..."
  kill "$(lsof -ti :"$GEYSERITE_PORT")" 2>/dev/null || true
  sleep 2
fi

# Start Geyserite in background (truncate logs from previous run)
echo "--- Starting Geyserite ---"
> "$SCRIPT_DIR/geyserite-stdout.log"
> "$SCRIPT_DIR/geyserite-stderr.log"
# It keeps its data where it is started
( cd "$PROJECT_ROOT" && RUST_LOG=debug exec cargo run -p geyserite-standalone \
  -- --config "$PROJECT_ROOT/config-rust.yml" \
  > "$SCRIPT_DIR/geyserite-stdout.log" 2> "$SCRIPT_DIR/geyserite-stderr.log" ) &
GEYSERITE_PID=$!

# Cleanup on exit (Geyserite + mock server; Docker/Paper persist across runs)
cleanup() {
  if kill -0 "$GEYSERITE_PID" 2>/dev/null; then
    kill "$GEYSERITE_PID" 2>/dev/null || true
    wait "$GEYSERITE_PID" 2>/dev/null || true
  fi
  if [ -n "$MOCK_SERVER_PID" ] && kill -0 "$MOCK_SERVER_PID" 2>/dev/null; then
    kill "$MOCK_SERVER_PID" 2>/dev/null || true
    wait "$MOCK_SERVER_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

# Wait for Geyserite to start listening (UDP port — nc -z only checks TCP)
# Instead, check stdout log for the "Done (3s)!" message
echo "Waiting for Geyserite to start on port $GEYSERITE_PORT..."
WAIT_START=$(date +%s)
while ! grep -q "Done (" "$SCRIPT_DIR/geyserite-stdout.log" 2>/dev/null; do
  if ! kill -0 "$GEYSERITE_PID" 2>/dev/null; then
    echo ""
    echo "=== GEYSERITE_CRASHED ==="
    echo "Geyserite process exited before becoming ready."
    echo "--- stdout (last 50 lines) ---"
    tail -50 "$SCRIPT_DIR/geyserite-stdout.log"
    echo "--- stderr (last 50 lines) ---"
    tail -50 "$SCRIPT_DIR/geyserite-stderr.log"
    exit 3
  fi
  NOW=$(date +%s)
  if (( NOW - WAIT_START > 60 )); then
    echo ""
    echo "=== GEYSERITE_TIMEOUT ==="
    echo "Geyserite did not start within 60 seconds."
    echo "--- stdout (last 50 lines) ---"
    tail -50 "$SCRIPT_DIR/geyserite-stdout.log"
    echo "--- stderr (last 50 lines) ---"
    tail -50 "$SCRIPT_DIR/geyserite-stderr.log"
    exit 3
  fi
  sleep 1
done

echo "Geyserite ready. Connecting programmatic client..."

# Run programmatic client
PACKETS_LOG="$SCRIPT_DIR/packets.log"
RESULT_FILE="$SCRIPT_DIR/result.json"

if [ "$USE_INTERACT" = true ]; then
  CLIENT_SCRIPT="interact-test.ts"
else
  CLIENT_SCRIPT="connect.ts"
fi

cd "$SCRIPT_DIR"
RESULT=$(npx tsx "$CLIENT_SCRIPT" --host 127.0.0.1 --port "$GEYSERITE_PORT" --timeout "$CONNECT_TIMEOUT" 2>"$PACKETS_LOG" || true)
cd "$PROJECT_ROOT"

# Extract only the first valid JSON line (client may output extra lines on close)
RESULT=$(echo "$RESULT" | head -1)
echo "$RESULT" > "$RESULT_FILE"

# Log this iteration
echo "" >> "$RESULT_LOG"
echo "=== $(date -Iseconds) ===" >> "$RESULT_LOG"
echo "$RESULT" >> "$RESULT_LOG"

# Parse result
STATUS=$(echo "$RESULT" | jq -r '.status // "UNKNOWN"')

if [ "$STATUS" = "SUCCESS" ] || [ "$STATUS" = "ALL_PASS" ]; then
  echo ""
  echo "========================================="
  echo "  SUCCESS — Client fully joined Geyserite"
  echo "========================================="
  echo ""
  echo "Total packets received: $(echo "$RESULT" | jq -r '.totalPackets')"
  echo "Elapsed: $(echo "$RESULT" | jq -r '.elapsedMs')ms"
  exit 0
fi

# Print diagnosis for the agent
echo ""
echo "========================================="
echo "  NEEDS FIX — Connection failed"
echo "========================================="
echo ""
echo "Status:       $STATUS"
echo "Last packet:  $(echo "$RESULT" | jq -r '.lastPacket // "none"')"
echo "Total packets: $(echo "$RESULT" | jq -r '.totalPackets // 0')"
echo "Error:        $(echo "$RESULT" | jq -r '.error // "none"')"
echo "Elapsed:      $(echo "$RESULT" | jq -r '.elapsedMs // 0')ms"
echo ""
echo "--- DIAGNOSIS ---"
echo "Problem:      $(echo "$RESULT" | jq -r '.diagnosis.problem // "unknown"')"
echo "Fix location: $(echo "$RESULT" | jq -r '.diagnosis.fixLocation // "unknown"')"
echo "Hint:         $(echo "$RESULT" | jq -r '.diagnosis.hint // "none"')"
echo "Reference:    $(echo "$RESULT" | jq -r '.diagnosis.reference // "none"')"
echo ""
echo "--- PACKET SEQUENCE (last 20) ---"
tail -20 "$PACKETS_LOG" 2>/dev/null || echo "(no packet log)"
echo ""
echo "--- GEYSERITE LOGS (last 30 lines) ---"
tail -30 "$SCRIPT_DIR/geyserite-stderr.log" 2>/dev/null || echo "(no logs)"
echo ""
echo "Full result: $RESULT_FILE"
echo "Full packets: $PACKETS_LOG"
echo "Geyserite logs: $SCRIPT_DIR/geyserite-stderr.log"

exit 2
