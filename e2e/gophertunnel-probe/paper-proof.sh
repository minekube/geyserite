#!/usr/bin/env bash
# Run the bounded current-protocol gophertunnel scenario against a real local
# offline-mode Paper 26.2 backend. Docker supplies Java 25 because Paper 26.2
# requires it; the host does not need a local JRE.
# No artifact contains player identity, packet payloads, coordinates or raw
# server errors.
set -euo pipefail

if [[ "${1:-}" == "--floodgate" ]]; then
  shift
  exec "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/paper-floodgate-proof.sh" "$@"
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
COMPOSE="$ROOT/e2e/docker-compose.yml"
RUN_DIR="$(mktemp -d "${TMPDIR:-/tmp}/geyserite-paper-proof.XXXXXX")"
PROOF_NOT_BEFORE_UNIX_MS="$(python3 -c 'import time; print(time.time_ns() // 1_000_000)')"
RAW_PROOF_NONCE="${GEYSERITE_E2E_NONCE:-m1-${PROOF_NOT_BEFORE_UNIX_MS}-$$}"
# Keep the marker nonce and Compose project name in the same bounded alphabet.
# Lower-casing is deterministic; anything else fails closed instead of being
# silently collapsed into a colliding project name.
if [[ ! "$RAW_PROOF_NONCE" =~ ^[A-Za-z0-9-]{1,32}$ ]]; then
  echo "GEYSERITE_E2E_NONCE must be 1-32 ASCII alphanumeric or hyphen characters" >&2
  exit 2
fi
PROOF_NONCE="$(LC_ALL=C printf '%s' "$RAW_PROOF_NONCE" | tr '[:upper:]' '[:lower:]')"
export GEYSERITE_E2E_NONCE="$PROOF_NONCE"
export GEYSERITE_E2E_MARKER_NOT_BEFORE_UNIX_MS="$PROOF_NOT_BEFORE_UNIX_MS"
# Docker assigns an ephemeral host port for this project. Together with the
# project-specific container and volume this makes concurrent local proofs
# independent of one another.
export GEYSERITE_E2E_PAPER_HOST_PORT=0
PROJECT="geyserite-e2e-proof-${PROOF_NONCE}"
compose() { docker compose -p "$PROJECT" -f "$COMPOSE" "$@"; }
paper_container() { compose ps -q paper; }
# A project-unique volume is part of the fixture contract: reusing the
# ordinary e2e paper-data volume can boot Paper with a stale observer JAR.
# It is removed only by this project-scoped cleanup, never by a broad prune.
cleanup() { compose down --remove-orphans --volumes >/dev/null 2>&1 || true; }
trap cleanup EXIT

echo "run dir: $RUN_DIR"
compose up --build -d paper
for _ in $(seq 1 72); do
  PAPER_CONTAINER="$(paper_container)"
  health="$(docker inspect --format='{{.State.Health.Status}}' "$PAPER_CONTAINER" 2>/dev/null || true)"
  [[ "$health" == healthy ]] && break
  sleep 2
done
[[ "${health:-}" == healthy ]] || { echo "Paper did not become healthy"; exit 1; }
PAPER_BINDING="$(compose port paper 25565)"
PAPER_PORT="${PAPER_BINDING##*:}"
[[ "$PAPER_PORT" =~ ^[0-9]+$ ]] || { echo "Paper host port could not be resolved"; exit 1; }
# The standalone Bedrock listener is also per-run. Selecting an ephemeral UDP
# port avoids a second fixed-host-port collision between concurrent proofs.
PROBE_PORT="$(python3 - <<'PY'
import socket
with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
    sock.bind(("127.0.0.1", 0))
    print(sock.getsockname()[1])
PY
)"
[[ "$PROBE_PORT" =~ ^[0-9]+$ && "$PROBE_PORT" != 0 ]] || { echo "Probe UDP port could not be resolved"; exit 1; }

PROBE_SCENARIO_ARGS=(-scenario basic-actions -result "$RUN_DIR/result.json" -hold 3s)
if [[ -n "$PROOF_NONCE" ]]; then
  PROBE_SCENARIO_ARGS+=(-nonce "$PROOF_NONCE")
fi
GEYSERITE_JAVA_HOST=127.0.0.1 GEYSERITE_JAVA_PORT="$PAPER_PORT" GEYSERITE_PROBE_PORT="$PROBE_PORT" \
  "$ROOT/e2e/gophertunnel-probe/run.sh" -- "${PROBE_SCENARIO_ARGS[@]}"

# Only static event labels are allowed. A missing joined/animation/command
# boundary/marker event fails the proof. `interact` is intentionally captured
# when Paper emits it but is not mandatory: modern Bedrock OpenInventory is not
# a Bukkit interaction.
compose exec -T paper sh -c 'cat /data/plugins/GeyseriteE2EObserver/events.jsonl' > "$RUN_DIR/observer.jsonl"
python3 - "$RUN_DIR/result.json" "$RUN_DIR/observer.jsonl" "$PROOF_NONCE" "$PROOF_NOT_BEFORE_UNIX_MS" <<'PY'
import json, sys, time
result = json.load(open(sys.argv[1]))
if result.get("schema") != "geyserite.e2e-result-v1" or result.get("v") != 1:
    raise SystemExit("invalid result schema")
if result.get("scenario") != "basic-actions" or set(result.get("actions", [])) != {"player_auth_input_x3", "animate", "interact", "marker_command"}:
    raise SystemExit("incomplete bounded action scenario")
if not {"spawn_contract", "basic_actions", "clean_hold_disconnect"} <= set(result.get("passed", [])) or result.get("failed"):
    raise SystemExit("scenario assertions did not all pass")
events = [json.loads(line) for line in open(sys.argv[2]) if line.strip()]
expected_nonce = sys.argv[3]
not_before = int(sys.argv[4])
CLOCK_SKEW_TOLERANCE_MS = 120_000
local_now = time.time_ns() // 1_000_000
required = ("paper_ready", "joined", "animation", "command_preprocess", "command_dispatch", "marker_sender_player", "marker_args_exact", "marker_nonce_valid", "marker_time_fresh", "marker")
allowed = set(required) | {"interact"}
# This ordinary Paper fixture intentionally has no Floodgate plugin, so no
# Floodgate identity event belongs to this contract. BedrockAnimateTranslator
# schedules a Java arm swing half a tick later, and the immediate command
# chain can therefore reach Paper first. Enforce this ordinary causal graph,
# not a false total order between independent actions.
ordinary_event_parents = {
    "joined": ("paper_ready",),
    "animation": ("joined",),
    "command_preprocess": ("joined",),
    "command_dispatch": ("command_preprocess",),
    "marker_sender_player": ("command_dispatch",),
    "marker_args_exact": ("marker_sender_player",),
    "marker_nonce_valid": ("marker_args_exact",),
    "marker_time_fresh": ("marker_nonce_valid",),
    "marker": ("marker_time_fresh",),
}
def marker_time_is_fresh(observed_at):
    if observed_at < 0 or not_before < 0 or local_now < 0:
        return False
    if observed_at > local_now and observed_at - local_now > CLOCK_SKEW_TOLERANCE_MS:
        return False
    return observed_at >= not_before or not_before - observed_at <= CLOCK_SKEW_TOLERANCE_MS
def valid_event(e):
    if e.get("schema") != "geyserite.paper-observer-v1" or e.get("v") != 1 or e.get("event") not in allowed:
        return False
    if e["event"] == "marker":
        return set(e) == {"schema", "v", "event", "nonce", "observed_at_unix_ms"} and e.get("nonce") == expected_nonce and type(e.get("observed_at_unix_ms")) is int and marker_time_is_fresh(e["observed_at_unix_ms"])
    return set(e) == {"schema", "v", "event"}
if any(not valid_event(e) for e in events):
    raise SystemExit("unsafe observer record")
counts = {event: 0 for event in allowed}
seen = set()
for event in events:
    name = event["event"]
    counts[name] += 1
    if counts[name] > 1:
        raise SystemExit("Paper observer emitted a duplicate bounded event")
    if not all(parent in seen for parent in ordinary_event_parents.get(name, ())):
        raise SystemExit("Paper observer progression was out of order")
    seen.add(name)
if any(counts[event] != 1 for event in required) or counts["interact"] > 1:
    raise SystemExit("Paper did not observe required bounded events")
print("Paper observer proof: PASS (paper_ready, joined, animation, command_preprocess, command_dispatch, marker gates, marker)")
PY
echo "safe result: $RUN_DIR/result.json"
echo "safe observer: $RUN_DIR/observer.jsonl"
