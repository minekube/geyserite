#!/usr/bin/env bash
# Reproduce and diagnose a real protocol-2168 Bedrock join against Geyserite,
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

XBOX=0
if [[ "${1:-}" == "--xbox" ]]; then XBOX=1; shift; fi
if [[ "${1:-}" == "--" ]]; then shift; fi

RUN_DIR="$(mktemp -d "${TMPDIR:-/tmp}/geyserite-probe.XXXXXX")"
echo "run dir: $RUN_DIR"

cleanup() {
  [[ -n "${GEYSERITE_PID:-}" ]] && kill "$GEYSERITE_PID" 2>/dev/null
  return 0
}
trap cleanup EXIT

echo "==> building"
( cd "$ROOT" && cargo build --release -p geyserite-standalone ) || exit 1
( cd "$ROOT/e2e/gophertunnel-probe" && go build -o "$RUN_DIR/probe" . ) || exit 1

# validate-bedrock-login must be false for an offline identity and true for a
# real Xbox one, so the config follows the auth mode rather than the reverse.
VALIDATE=false
[[ $XBOX -eq 1 ]] && VALIDATE=true
cat > "$RUN_DIR/config.yml" <<EOF
bedrock:
  address: 0.0.0.0:$PORT
  motd1: "Geyserite"
  motd2: "Probe"
  server_name: "Geyserite"
remote:
  address: $JAVA_HOST
  port: $JAVA_PORT
  auth-type: offline
advanced:
  bedrock:
    validate-bedrock-login: $VALIDATE
  packet-capture:
    enabled: false
EOF

echo "==> starting Geyserite on udp/$PORT (java $JAVA_HOST:$JAVA_PORT)"
# exec, so $! is Geyserite itself rather than a wrapper subshell that the cleanup
# trap would kill while leaving the server holding udp/$PORT - which makes the next
# run die with AddrBindErr.
( cd "$ROOT" && RUST_LOG="${RUST_LOG:-info}" exec "$ROOT/target/release/geyserite" \
    --config "$RUN_DIR/config.yml" > "$RUN_DIR/geyserite.log" 2>&1 ) &
GEYSERITE_PID=$!

for _ in $(seq 1 60); do
  grep -q "started successfully" "$RUN_DIR/geyserite.log" 2>/dev/null && break
  kill -0 "$GEYSERITE_PID" 2>/dev/null || { echo "Geyserite exited early:"; tail -30 "$RUN_DIR/geyserite.log"; exit 1; }
  sleep 0.5
done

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
# Geyserite encodes in a way a real 2168 client cannot parse.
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
    print("    none: every packet decoded cleanly against protocol 2168")
for (name, verdict), n in counts.most_common():
    r = first[(name, verdict)]
    print(f"{n:5d}  {name:28s} {verdict:14s} first@{r['ts'] / 1000:.0f}ms  {r['detail'][:90]}")
PY

echo
echo "safe probe log  : $RUN_DIR/probe.txt"
echo "safe trace-v2   : $RUN_DIR/packets.jsonl"
echo "local-only log  : $RUN_DIR/geyserite.log (not artifact-safe)"
tail -3 "$RUN_DIR/probe.txt"
exit $PROBE_STATUS
