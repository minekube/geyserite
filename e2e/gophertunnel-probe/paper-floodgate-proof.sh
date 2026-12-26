#!/usr/bin/env bash
# One hermetic, synthetic Floodgate proof. It uses a current-protocol
# gophertunnel client, pinned Paper/Floodgate inputs, and ephemeral local state;
# it does not use a Microsoft/Xbox account or a physical client.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
COMPOSE="$ROOT/e2e/docker-compose.yml"
MODE="${GEYSERITE_E2E_MODE:-local}"
RUN_PARENT="${TMPDIR:-/tmp}"

unavailable() {
  printf '%s\n' "synthetic Floodgate proof prerequisite unavailable: $1" >&2
  [[ "$MODE" == "agentos" ]] && exit 1
  exit 77
}

fail() {
  printf '%s\n' "$1" >&2
  exit 1
}

# Validate every caller-controlled input before creating the AES-key directory.
case "$MODE" in local|agentos) ;; *) unavailable mode ;; esac
command -v docker >/dev/null 2>&1 || unavailable docker
docker compose version >/dev/null 2>&1 || unavailable docker-compose
command -v python3 >/dev/null 2>&1 || unavailable python3
command -v od >/dev/null 2>&1 || unavailable od
[[ -d "$RUN_PARENT" && -w "$RUN_PARENT" ]] || unavailable temp-directory
[[ -d /dev/shm && -w /dev/shm ]] || unavailable tmpfs-/dev/shm

STARTED_UNIX_MS="$(python3 -c 'import time; print(time.time_ns() // 1_000_000)')"
NONCE="fg-$(od -An -N12 -tx1 /dev/urandom | tr -d '[:space:]')"
[[ "$NONCE" =~ ^[a-z0-9-]{1,32}$ ]] || fail "synthetic nonce generation failed"
PROJECT="geyserite-e2e-floodgate-${NONCE}"

RUN_DIR="$(mktemp -d "$RUN_PARENT/geyserite-floodgate-proof.XXXXXX")"
PROBE_PID=""
KEY_DIR=""
KEY_FILE=""
COMPOSE_UP=0
CLEANED=0
compose() { docker compose -p "$PROJECT" -f "$COMPOSE" "$@"; }
cleanup() {
  local cleanup_status=0
  [[ "$CLEANED" -eq 1 ]] && return 0
  CLEANED=1
  set +e
  if [[ -n "$PROBE_PID" ]]; then
    kill "$PROBE_PID" 2>/dev/null || true
    wait "$PROBE_PID" 2>/dev/null || true
  fi
  if [[ "$COMPOSE_UP" -eq 1 ]]; then
    if ! compose down --remove-orphans --volumes --rmi local >"$RUN_DIR/cleanup.log" 2>&1; then
      printf '%s\n' "synthetic Floodgate cleanup failed" >&2
      cleanup_status=1
    fi
    COMPOSE_UP=0
  fi
  if [[ -n "$KEY_DIR" ]] && ! rm -rf "$KEY_DIR" >/dev/null 2>&1; then
    printf '%s\n' "synthetic Floodgate key cleanup failed" >&2
    cleanup_status=1
  fi
  if ! rm -rf "$RUN_DIR" >/dev/null 2>&1; then
    printf '%s\n' "synthetic Floodgate run cleanup failed" >&2
    cleanup_status=1
  fi
  return "$cleanup_status"
}
# The first allocation may be interrupted; install cleanup before allocating a key.
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

KEY_DIR="$(mktemp -d /dev/shm/geyserite-floodgate-key.XXXXXX)"
KEY_FILE="$KEY_DIR/key.pem"
umask 077
dd if=/dev/urandom of="$KEY_FILE" bs=16 count=1 status=none
cat > "$KEY_DIR/config.yml" <<'EOF'
key-file-name: key.pem
# As in the config that Floodgate writes itself. The server refuses names with a space
replace-spaces: true
metrics:
  enabled: false
player-link:
  enabled: false
  require-link: false
  enable-global-linking: false
config-version: 3
EOF

export GEYSERITE_E2E_NONCE="$NONCE"
export GEYSERITE_E2E_MARKER_NOT_BEFORE_UNIX_MS="$STARTED_UNIX_MS"
export GEYSERITE_E2E_FLOODGATE_DIR="$KEY_DIR"
export GEYSERITE_E2E_FLOODGATE_PAPER_HOST_PORT=0
COMPOSE_UP=1
compose up --build -d paper-floodgate >"$RUN_DIR/compose.log" 2>&1 || fail "pinned Paper/Floodgate startup failed"
for _ in $(seq 1 120); do
  container="$(compose ps -q paper-floodgate)"
  health="$(docker inspect --format='{{.State.Health.Status}}' "$container" 2>/dev/null || true)"
  [[ "$health" == healthy ]] && break
  sleep 2
done
[[ "${health:-}" == healthy ]] || fail "pinned Paper/Floodgate was not ready"
binding="$(compose port paper-floodgate 25565)"
paper_port="${binding##*:}"
[[ "$paper_port" =~ ^[0-9]+$ && "$paper_port" != 0 ]] || fail "dynamic Paper port unavailable"
probe_port="$(python3 - <<'PY'
import socket
with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
    sock.bind(("127.0.0.1", 0))
    print(sock.getsockname()[1])
PY
)"
[[ "$probe_port" =~ ^[0-9]+$ && "$probe_port" != 0 ]] || fail "dynamic Bedrock port unavailable"

ready="$RUN_DIR/geyserite-ready"
continue_login="$RUN_DIR/allow-sole-login"
GEYSERITE_PROBE_REMOVE_RUN_DIR=true GEYSERITE_AUTH_TYPE=floodgate GEYSERITE_FLOODGATE_KEY_FILE="$KEY_FILE" \
GEYSERITE_JAVA_HOST=127.0.0.1 GEYSERITE_JAVA_PORT="$paper_port" GEYSERITE_PROBE_PORT="$probe_port" \
  "$ROOT/e2e/gophertunnel-probe/run.sh" --ready-file "$ready" --continue-file "$continue_login" -- \
    -scenario basic-actions -result "$RUN_DIR/result.json" -hold 3s -nonce "$NONCE" -name "Flood gate" \
    >"$RUN_DIR/probe.log" 2>&1 &
PROBE_PID=$!
for _ in $(seq 1 120); do
  [[ -e "$ready" ]] && break
  if ! kill -0 "$PROBE_PID" 2>/dev/null; then
    cat "$RUN_DIR/probe.log" >&2
    fail "Geyserite did not finish cached Floodgate startup"
  fi
  sleep 0.5
done
[[ -e "$ready" ]] || fail "timed out waiting for cached Floodgate startup"

# The sole Bedrock login is released only after the startup-loaded key has gone.
LOGIN_NOT_BEFORE_UNIX_MS="$(python3 -c 'import time; print(time.time_ns() // 1_000_000)')"
rm -f "$KEY_FILE"
[[ ! -e "$KEY_FILE" ]] || fail "Floodgate key remained before sole login"
touch "$continue_login"
if ! wait "$PROBE_PID"; then
  PROBE_PID=""
  # What the probe says about packets and its end, without the log of the proxy
  cat "$RUN_DIR/probe.log" >&2
  fail "synthetic Floodgate probe failed"
fi
PROBE_PID=""
[[ ! -e "$KEY_FILE" ]] || fail "Floodgate key reappeared after sole login"

compose exec -T paper-floodgate sh -c 'cat /data/plugins/GeyseriteE2EObserver/events.jsonl' >"$RUN_DIR/observer.jsonl" 2>/dev/null || fail "Paper observer evidence unavailable"
# Paper output is potentially identity-bearing. Reduce it in a streaming
# process before it can leave the ephemeral run directory; the classifier
# emits only reviewed booleans and never reflects a source line. This is a
# failure-triage signal, not proof of command delivery.
compose logs --no-color paper-floodgate 2>/dev/null \
  | python3 "$ROOT/e2e/gophertunnel-probe/classify-paper-log.py" >"$RUN_DIR/paper-log-classifier.json" \
  || fail "Paper log classifier failed"
if ! evidence="$(python3 "$ROOT/e2e/gophertunnel-probe/validate-paper-floodgate-observer.py" "$RUN_DIR/result.json" "$RUN_DIR/observer.jsonl" "$NONCE" "$LOGIN_NOT_BEFORE_UNIX_MS")"; then
  # The caller may retain only this canonical diagnostic; no Paper log or
  # observer event content is printed on the failure path.
  cat "$RUN_DIR/paper-log-classifier.json"
  fail "Paper observer contract failed"
fi
if ! cleanup; then
  trap - EXIT
  exit 1
fi
trap - EXIT
printf '%s\n' "$evidence"
