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
#   bash e2e/auto-client/converge.sh [--skip-build] [--timeout MS]
#
# The agent should:
#   1. Run this script
#   2. If exit 2: read diagnosis, fix the identified packet handler
#   3. Run again — should get one packet further
#   4. Repeat until exit 0

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
GEYSERITE_PORT=19132
PAPER_PORT=25565
CONNECT_TIMEOUT=30000
SKIP_BUILD=false
RESULT_LOG="$SCRIPT_DIR/convergence.log"

# Parse args
while [[ $# -gt 0 ]]; do
  case $1 in
    --skip-build) SKIP_BUILD=true; shift ;;
    --timeout) CONNECT_TIMEOUT="$2"; shift 2 ;;
    *) echo "Unknown arg: $1"; exit 3 ;;
  esac
done

# Ensure dependencies are installed
if [ ! -d "$SCRIPT_DIR/node_modules" ]; then
  echo "Installing auto-client dependencies..."
  cd "$SCRIPT_DIR" && npm install
  cd "$PROJECT_ROOT"
fi

# Check Paper server is running
if ! nc -z 127.0.0.1 "$PAPER_PORT" 2>/dev/null; then
  echo "ERROR: Paper server not running on port $PAPER_PORT"
  echo "Start it first: cd minecraft-server && java -jar paper*.jar --nogui"
  exit 3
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

# Start Geyserite in background
echo "--- Starting Geyserite ---"
RUST_LOG=info cargo run -p geyserite-standalone --manifest-path "$PROJECT_ROOT/Cargo.toml" \
  -- --config "$PROJECT_ROOT/config-rust.yml" \
  > "$SCRIPT_DIR/geyserite-stdout.log" 2> "$SCRIPT_DIR/geyserite-stderr.log" &
GEYSERITE_PID=$!

# Cleanup on exit
cleanup() {
  if kill -0 "$GEYSERITE_PID" 2>/dev/null; then
    kill "$GEYSERITE_PID" 2>/dev/null || true
    wait "$GEYSERITE_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

# Wait for Geyserite to start listening
echo "Waiting for Geyserite to start on port $GEYSERITE_PORT..."
WAIT_START=$(date +%s)
while ! nc -z 127.0.0.1 "$GEYSERITE_PORT" 2>/dev/null; do
  if ! kill -0 "$GEYSERITE_PID" 2>/dev/null; then
    echo ""
    echo "=== GEYSERITE_CRASHED ==="
    echo "Geyserite process exited before becoming ready."
    echo "--- stderr (last 50 lines) ---"
    tail -50 "$SCRIPT_DIR/geyserite-stderr.log"
    exit 3
  fi
  NOW=$(date +%s)
  if (( NOW - WAIT_START > 30 )); then
    echo ""
    echo "=== GEYSERITE_TIMEOUT ==="
    echo "Geyserite did not start within 30 seconds."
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

cd "$SCRIPT_DIR"
RESULT=$(bun run connect.ts --host 127.0.0.1 --port "$GEYSERITE_PORT" --timeout "$CONNECT_TIMEOUT" 2>"$PACKETS_LOG" || true)
cd "$PROJECT_ROOT"

echo "$RESULT" > "$RESULT_FILE"

# Log this iteration
echo "" >> "$RESULT_LOG"
echo "=== $(date -Iseconds) ===" >> "$RESULT_LOG"
echo "$RESULT" >> "$RESULT_LOG"

# Parse result
STATUS=$(echo "$RESULT" | jq -r '.status // "UNKNOWN"')

if [ "$STATUS" = "SUCCESS" ]; then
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
