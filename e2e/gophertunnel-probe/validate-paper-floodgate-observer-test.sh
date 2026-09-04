#!/bin/sh
# Regression vectors for the exact Paper/Floodgate observer validator.
set -eu

validator=${1:?validator path is required}
tmp=$(mktemp -d)
cleanup() {
  rm -rf "$tmp"
}
trap cleanup EXIT HUP INT TERM

cat >"$tmp/result.json" <<'EOF'
{"schema":"geyserite.e2e-result-v1","v":1,"bedrock_protocol":2169,"scenario":"basic-actions","actions":["player_auth_input_x3","animate","interact","marker_command"],"passed":["spawn_contract","basic_actions","clean_hold_disconnect"]}
EOF
cat >"$tmp/observer.jsonl" <<'EOF'
{"schema":"geyserite.paper-observer-v1","v":1,"event":"paper_ready"}
{"schema":"geyserite.paper-observer-v1","v":1,"event":"joined"}
{"schema":"geyserite.paper-observer-v1","v":1,"event":"floodgate_identity"}
{"schema":"geyserite.paper-observer-v1","v":1,"event":"animation"}
{"schema":"geyserite.paper-observer-v1","v":1,"event":"command_preprocess"}
{"schema":"geyserite.paper-observer-v1","v":1,"event":"command_dispatch"}
{"schema":"geyserite.paper-observer-v1","v":1,"event":"marker_sender_player"}
{"schema":"geyserite.paper-observer-v1","v":1,"event":"marker_args_exact"}
{"schema":"geyserite.paper-observer-v1","v":1,"event":"marker_nonce_valid"}
{"schema":"geyserite.paper-observer-v1","v":1,"event":"marker_time_fresh"}
{"schema":"geyserite.paper-observer-v1","v":1,"event":"marker","nonce":"probe-nonce","observed_at_unix_ms":100}
EOF

python3 "$validator" "$tmp/result.json" "$tmp/observer.jsonl" probe-nonce 100 >/dev/null
python3 - "$validator" "$tmp" <<'PY'
# Table-driven causal-DAG regressions. These exercise the CLI, not an internal
# helper, so every accepted/rejected vector uses the same parser as the proof.
import json
import subprocess
import sys
from pathlib import Path

validator = sys.argv[1]
tmp = Path(sys.argv[2])
result = tmp / "result.json"
nonce = "probe-nonce"
base_names = (
    "paper_ready", "joined", "floodgate_identity", "animation",
    "command_preprocess", "command_dispatch", "marker_sender_player",
    "marker_args_exact", "marker_nonce_valid", "marker_time_fresh", "marker",
)
edges = (
    ("paper_ready", "joined"),
    ("joined", "floodgate_identity"),
    ("floodgate_identity", "animation"),
    ("floodgate_identity", "command_preprocess"),
    ("command_preprocess", "command_dispatch"),
    ("command_dispatch", "marker_sender_player"),
    ("marker_sender_player", "marker_args_exact"),
    ("marker_args_exact", "marker_nonce_valid"),
    ("marker_nonce_valid", "marker_time_fresh"),
    ("marker_time_fresh", "marker"),
)

def record(name):
    if name == "marker":
        return {"schema": "geyserite.paper-observer-v1", "v": 1, "event": name, "nonce": nonce, "observed_at_unix_ms": 100}
    return {"schema": "geyserite.paper-observer-v1", "v": 1, "event": name}

def run(records, label):
    observer = tmp / f"causal-{label}.jsonl"
    observer.write_text("".join(json.dumps(item, separators=(",", ":")) + "\n" for item in records))
    return subprocess.run(
        [sys.executable, validator, str(result), str(observer), nonce, "100"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    ).returncode

base = [record(name) for name in base_names]
# The real Rust translator schedules animation half a tick after immediate
# command forwarding. A terminal command chain followed by animation is valid.
deferred = [item for item in base if item["event"] != "animation"] + [record("animation")]
if run(deferred, "deferred-animation") != 0:
    raise SystemExit("validator rejected a valid deferred animation")

for parent, child in edges:
    inverted = [item for item in base if item["event"] != child]
    parent_index = next(index for index, item in enumerate(inverted) if item["event"] == parent)
    inverted.insert(parent_index, record(child))
    if run(inverted, f"inverted-{parent}-{child}") == 0:
        raise SystemExit(f"validator accepted inverted causal edge {parent}->{child}")

for missing in base_names:
    omitted = [item for item in base if item["event"] != missing]
    if run(omitted, f"missing-{missing}") == 0:
        raise SystemExit(f"validator accepted missing mandatory event {missing}")
PY
python3 - "$validator" <<'PY'
import importlib.util
import sys

spec = importlib.util.spec_from_file_location("validator", sys.argv[1])
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

now = 1_000_000
boundary = now
cases = (
    (now - 120_000, True, "stale exact tolerance"),
    (now - 120_001, False, "stale one millisecond beyond tolerance"),
    (now + 120_000, True, "future exact tolerance"),
    (now + 120_001, False, "future one millisecond beyond tolerance"),
)
for observed_at, expected, name in cases:
    actual = module.marker_time_is_fresh(observed_at, boundary, now)
    if actual != expected:
        raise SystemExit(f"{name}: expected {expected}, got {actual}")
if module.marker_time_is_fresh(-1, boundary, now):
    raise SystemExit("negative observation was accepted")
if module.marker_time_is_fresh(now, -1, now):
    raise SystemExit("negative boundary was accepted")
if module.marker_time_is_fresh(now, boundary, -1):
    raise SystemExit("negative local clock was accepted")
PY
# A Paper container may be slightly behind the runner clock. The exact bounded
# tolerance is accepted, while stale and future timestamps still fail closed.
python3 "$validator" "$tmp/result.json" "$tmp/observer.jsonl" probe-nonce 120100 >/dev/null
if python3 "$validator" "$tmp/result.json" "$tmp/observer.jsonl" probe-nonce 120101 >/dev/null 2>&1; then
  printf '%s\n' "validator accepted a stale marker beyond clock tolerance" >&2
  exit 1
fi
future_marker=$(( $(python3 -c 'import time; print(time.time_ns() // 1_000_000)') + 240000 ))
sed "s/\"observed_at_unix_ms\":100/\"observed_at_unix_ms\":$future_marker/" "$tmp/observer.jsonl" >"$tmp/future-marker.jsonl"
if python3 "$validator" "$tmp/result.json" "$tmp/future-marker.jsonl" probe-nonce 0 >/dev/null 2>&1; then
  printf '%s\n' "validator accepted a future marker beyond clock tolerance" >&2
  exit 1
fi
sed '/"marker_time_fresh"/d' "$tmp/observer.jsonl" >"$tmp/missing-marker-gate.jsonl"
if python3 "$validator" "$tmp/result.json" "$tmp/missing-marker-gate.jsonl" probe-nonce 100 >/dev/null 2>&1; then
  printf '%s\n' "validator accepted an incomplete marker gate progression" >&2
  exit 1
fi
awk '
  /"event":"command_dispatch"/ { dispatch = $0; next }
  /"event":"marker_sender_player"/ { print; print dispatch; next }
  { print }
' "$tmp/observer.jsonl" >"$tmp/pre-dispatch-marker-gate.jsonl"
if python3 "$validator" "$tmp/result.json" "$tmp/pre-dispatch-marker-gate.jsonl" probe-nonce 100 >/dev/null 2>&1; then
  printf '%s\n' "validator accepted a marker gate before command dispatch" >&2
  exit 1
fi
awk '
  { print }
  /"event":"marker_nonce_valid"/ { print }
' "$tmp/observer.jsonl" >"$tmp/duplicate-marker-gate.jsonl"
if python3 "$validator" "$tmp/result.json" "$tmp/duplicate-marker-gate.jsonl" probe-nonce 100 >/dev/null 2>&1; then
  printf '%s\n' "validator accepted a duplicate mandatory marker gate" >&2
  exit 1
fi
printf '%s\n%s\n' \
  '{"schema":"geyserite.paper-observer-v1","v":1,"event":"interact"}' \
  '{"schema":"geyserite.paper-observer-v1","v":1,"event":"interact"}' >>"$tmp/observer.jsonl"
if python3 "$validator" "$tmp/result.json" "$tmp/observer.jsonl" probe-nonce 100 >/dev/null 2>&1; then
  printf '%s\n' "validator accepted duplicate optional interact" >&2
  exit 1
fi
printf '%s\n' "Paper Floodgate observer validator regression: PASS"
