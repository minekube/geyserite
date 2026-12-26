#!/usr/bin/env bash
# Reproduce and diagnose a real protocol-2169 Bedrock join against Geyserite,
# unattended, in one command.
#
#   bash e2e/gophertunnel-probe/run.sh              # offline identity (default)
#   bash e2e/gophertunnel-probe/run.sh --xbox       # real Xbox-authenticated
#   bash e2e/gophertunnel-probe/run.sh -- -v        # pass extra probe flags
#
# It starts a Geyserite instance dedicated to this probe on its own port, so it
# never disturbs an instance a human is connecting a phone to, and so every run
# gets a fresh process. The fresh process matters: rak-rs keys connections by
# source address and only reaps a dead one after a 15s inactivity timeout, so
# reconnecting to a long-lived process within that window silently collides with
# the stale entry and the client receives nothing.
#
# Artifacts land in a run directory under $TMPDIR, never in the repo. Only
# packets.jsonl follows trace-v2; server logs remain local diagnostics and must
# not be uploaded without an independent secret scan.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PORT="${GEYSERITE_PROBE_PORT:-19133}"
JAVA_HOST="${GEYSERITE_JAVA_HOST:-127.0.0.1}"
JAVA_PORT="${GEYSERITE_JAVA_PORT:-25565}"
REMOVE_RUN_DIR="${GEYSERITE_PROBE_REMOVE_RUN_DIR:-false}"

XBOX=0
READY_FILE=""
CONTINUE_FILE=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --xbox) XBOX=1; shift ;;
    --ready-file) READY_FILE="${2:?--ready-file requires a path}"; shift 2 ;;
    --continue-file) CONTINUE_FILE="${2:?--continue-file requires a path}"; shift 2 ;;
    --) shift; break ;;
    *) break ;;
  esac
done
[[ -z "$CONTINUE_FILE" || -n "$READY_FILE" ]] || { echo "--continue-file requires --ready-file" >&2; exit 2; }
if [[ "${1:-}" == "--" ]]; then shift; fi

valid_port() {
  [[ "$1" =~ ^[0-9]{1,5}$ ]] && ((10#$1 >= 1 && 10#$1 <= 65535))
}
[[ "$JAVA_HOST" =~ ^[A-Za-z0-9.:-]{1,255}$ ]] || { echo "Java backend host is invalid" >&2; exit 2; }
valid_port "$PORT" || { echo "Bedrock port is invalid" >&2; exit 2; }
valid_port "$JAVA_PORT" || { echo "Java backend port is invalid" >&2; exit 2; }
case "$REMOVE_RUN_DIR" in true|false) ;; *) echo "probe cleanup mode is invalid" >&2; exit 2;; esac

RUN_DIR="$(mktemp -d "${TMPDIR:-/tmp}/geyserite-probe.XXXXXX")"

cleanup() {
  if [[ -n "${GEYSERITE_PID:-}" ]]; then
    kill "$GEYSERITE_PID" 2>/dev/null || true
    wait "$GEYSERITE_PID" 2>/dev/null || true
  fi
  [[ "$REMOVE_RUN_DIR" == true ]] && rm -rf "$RUN_DIR"
  return 0
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

echo "==> building"
# GEYSERITE_BIN is another proxy, one that is built already
[[ -n "${GEYSERITE_BIN:-}" ]] || ( cd "$ROOT" && cargo build --locked --release -p geyserite-standalone ) || exit 1
( cd "$ROOT/e2e/gophertunnel-probe" && go build -mod=readonly -o "$RUN_DIR/probe" . ) || exit 1

# validate-bedrock-login must be false for an offline identity and true for a
# real Xbox one, so the config follows the auth mode rather than the reverse.
VALIDATE=false
[[ $XBOX -eq 1 ]] && VALIDATE=true
AUTH_TYPE="${GEYSERITE_AUTH_TYPE:-offline}"
FLOODGATE_KEY_FILE="${GEYSERITE_FLOODGATE_KEY_FILE:-}"
case "$AUTH_TYPE" in
  offline) ;;
  Floodgate|floodgate)
    AUTH_TYPE="floodgate"
    [[ -n "$FLOODGATE_KEY_FILE" && -f "$FLOODGATE_KEY_FILE" ]] || { echo "Floodgate key is unavailable" >&2; exit 2; }
    KEY_BYTES="$(wc -c < "$FLOODGATE_KEY_FILE" | tr -d '[:space:]')"
    case "$KEY_BYTES" in 16|24|32) ;; *) echo "Floodgate key has an invalid length" >&2; exit 2;; esac
    ;;
  *) echo "Unsupported synthetic auth mode" >&2; exit 2 ;;
esac
cat > "$RUN_DIR/config.yml" <<EOF
bedrock:
  address: 0.0.0.0
  port: $PORT
  # gophertunnel dials RakNet, which needs a UDP port besides NetherNet's
  transport: both
  webrtc-port: $((PORT + 100))
motd:
  primary-motd: "Geyserite"
  secondary-motd: "Probe"
  passthrough-motd: false
  passthrough-player-counts: false
gameplay:
  server-name: "Geyserite"
java:
  address: $JAVA_HOST
  port: $JAVA_PORT
  auth-type: $AUTH_TYPE
advanced:
  bedrock:
    validate-bedrock-login: $VALIDATE
  floodgate-key-file: $FLOODGATE_KEY_FILE
# This script waits for an English message
default-locale: en_us
config-version: 12
EOF

echo "==> starting Geyserite on udp/$PORT (java $JAVA_HOST:$JAVA_PORT)"
# exec, so $! is Geyserite itself rather than a wrapper subshell that the cleanup
# trap would kill while leaving the server holding udp/$PORT - which makes the next
# run die with AddrBindErr.
( cd "$RUN_DIR" && RUST_LOG="${RUST_LOG:-info}" exec "${GEYSERITE_BIN:-$ROOT/target/release/geyserite}" \
    --config "$RUN_DIR/config.yml" > "$RUN_DIR/geyserite.log" 2>&1 ) &
GEYSERITE_PID=$!

STARTED=0
for _ in $(seq 1 60); do
  if grep -q "Done (" "$RUN_DIR/geyserite.log" 2>/dev/null; then
    STARTED=1
    break
  fi
  kill -0 "$GEYSERITE_PID" 2>/dev/null || { echo "Geyserite exited before readiness" >&2; exit 1; }
  sleep 0.5
done
[[ "$STARTED" -eq 1 ]] || { echo "Geyserite did not report readiness" >&2; exit 1; }

if [[ -n "$READY_FILE" ]]; then
  : > "$READY_FILE"
fi
if [[ -n "$CONTINUE_FILE" ]]; then
  for _ in $(seq 1 120); do
    [[ -e "$CONTINUE_FILE" ]] && break
    kill -0 "$GEYSERITE_PID" 2>/dev/null || { echo "Geyserite exited before the login barrier" >&2; exit 1; }
    sleep 0.5
  done
  [[ -e "$CONTINUE_FILE" ]] || { echo "Timed out waiting for the login barrier" >&2; exit 1; }
fi

echo "==> probing"
# Offline is deliberately the normal mode for unattended CI.  It needs the
# legacy self-signed certificate *chain* (rather than gophertunnel's modern
# token-only shape) and KeepXBLIdentityData, which main.go enables for the
# offline dialer.  Do not override this to false: that silently bypasses the
# login path a real Bedrock client uses.
PROBE_ARGS=(-addr "127.0.0.1:$PORT" -jsonl "$RUN_DIR/packets.jsonl" -legacy-auth=true)
[[ $XBOX -eq 1 ]] && PROBE_ARGS+=(-xbox)
"$RUN_DIR/probe" "${PROBE_ARGS[@]}" "$@" > "$RUN_DIR/probe.txt" 2>&1
PROBE_STATUS=$?

# The ranked violation table is the actionable output: each row is a packet
# Geyserite encodes in a way a real 2169 client cannot parse.
python3 - "$RUN_DIR/packets.jsonl" <<'PY'
import collections, json, sys

counts, first, total = collections.Counter(), {}, 0
with open(sys.argv[1]) as f:
    for line in f:
        r = json.loads(line)
        total += 1
        if r["verdict"] in ("DECODE_ERROR", "TRAILING_BYTES", "UNKNOWN_ID"):
            key = (r["name"], r["verdict"])
            counts[key] += 1
            first.setdefault(key, r)

print(f"\n==> {total} packets, {sum(counts.values())} wire-format violations")
if not counts:
    print("    none: every packet decoded cleanly against protocol 2169")
for (name, verdict), n in counts.most_common():
    r = first[(name, verdict)]
    print(f"{n:5d}  {name:28s} {verdict:14s} first@{r['ts'] / 1000:.0f}ms  {r['detail'][:90]}")
PY

echo
echo "safe probe log  : $RUN_DIR/probe.txt"
echo "safe trace-v2   : $RUN_DIR/packets.jsonl"
echo "local-only log  : $RUN_DIR/geyserite.log (not artifact-safe)"
tail -3 "$RUN_DIR/probe.txt"
if [[ $PROBE_STATUS -ne 0 && $XBOX -eq 0 ]]; then
  # Nobody real is in it, and it is the only one that tells why
  echo "==> the end of the proxy's log"
  tail -n 30 "$RUN_DIR/geyserite.log"
fi
exit $PROBE_STATUS
