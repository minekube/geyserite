#!/bin/bash
# Quick-start script for e2e tests with native Paper server
# Usage: ./quick-start.sh [--docker]

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

USE_DOCKER=false
if [[ "$1" == "--docker" ]]; then
    USE_DOCKER=true
fi

echo "==> Geyserite E2E Test Quick Start"
echo

# Step 1: Check dependencies
echo "[1/5] Checking dependencies..."

if [ "$USE_DOCKER" = true ]; then
    if ! command -v docker &> /dev/null; then
        echo "Error: Docker not found. Install Docker or run without --docker flag."
        exit 1
    fi
    echo "  ✓ Docker available"
else
    if ! command -v java &> /dev/null; then
        echo "Error: Java not found. Install Java 21+ or run with --docker flag."
        exit 1
    fi
    JAVA_VERSION=$(java -version 2>&1 | head -n 1 | awk -F '"' '{print $2}' | awk -F '.' '{print $1}')
    if [ "$JAVA_VERSION" -lt 21 ]; then
        echo "Error: Java 21+ required (found: $JAVA_VERSION)"
        exit 1
    fi
    echo "  ✓ Java $JAVA_VERSION available"
fi

if ! command -v bun &> /dev/null; then
    echo "Error: Bun not found. Install from https://bun.sh"
    exit 1
fi
echo "  ✓ Bun available"

# Step 2: Install dependencies
echo
echo "[2/5] Installing Bun dependencies..."
bun install --silent

# Step 3: Start Paper server
echo
echo "[3/5] Starting Paper server..."
if [ "$USE_DOCKER" = true ]; then
    echo "  Using Docker Compose..."
    docker compose down --remove-orphans 2>/dev/null || true
    docker compose up -d paper
    echo "  Waiting for Paper to be ready..."
    timeout=120
    elapsed=0
    while ! docker compose logs paper 2>/dev/null | grep -q "Done"; do
        if [ $elapsed -ge $timeout ]; then
            echo "  Error: Paper did not start within ${timeout}s"
            docker compose logs paper
            exit 1
        fi
        sleep 2
        elapsed=$((elapsed + 2))
    done
else
    echo "  Using native Paper server..."
    ./scripts/native-paper.sh start
fi
echo "  ✓ Paper server ready"

# Step 4: Build Geyserite (optional - will likely fail with stubs)
echo
echo "[4/5] Building Geyserite..."
echo "  Note: Build may fail due to incomplete stubs - this is expected"
if cargo build -p geyserite-standalone 2>&1 | tail -5 | grep -q "Finished"; then
    echo "  ✓ Geyserite built successfully"
    GEYSERITE_BUILT=true
else
    echo "  ⚠ Geyserite build failed (expected - many stubs incomplete)"
    echo "  You can still test Paper server connectivity"
    GEYSERITE_BUILT=false
fi

# Step 5: Show next steps
echo
echo "[5/5] Setup complete!"
echo
echo "==> Next Steps:"
echo

if [ "$GEYSERITE_BUILT" = true ]; then
    echo "1. Run e2e tests:"
    echo "   bun test"
    echo
    echo "2. Or start Geyserite manually:"
    echo "   cargo run -p geyserite-standalone -- --config fixtures/config/test-config.yml"
    echo
else
    echo "1. Fix compilation errors in Geyserite:"
    echo "   cd .. && cargo build -p geyserite-standalone"
    echo
    echo "2. Then run tests:"
    echo "   cd e2e && bun test"
    echo
fi

echo "3. View Paper logs:"
if [ "$USE_DOCKER" = true ]; then
    echo "   docker compose logs -f paper"
else
    echo "   tail -f /tmp/geyserite-e2e-paper/server.log"
fi
echo

echo "4. Stop servers:"
if [ "$USE_DOCKER" = true ]; then
    echo "   docker compose down"
else
    echo "   ./scripts/native-paper.sh stop"
fi
echo

echo "==> Status:"
if [ "$USE_DOCKER" = true ]; then
    echo "  Paper: Running in Docker (port 25565)"
else
    echo "  Paper: Running natively (port 25565, /tmp/geyserite-e2e-paper)"
fi
echo "  Geyserite: $([ "$GEYSERITE_BUILT" = true ] && echo "Ready" || echo "Needs fixing")"
echo
