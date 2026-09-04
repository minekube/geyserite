#!/bin/sh
# Regression vectors for the actual inline validator embedded in paper-proof.sh.
# This is intentionally separate from the Floodgate validator: ordinary Paper
# has no Floodgate plugin and therefore no identity-event requirement.
set -eu

proof=${1:?paper-proof.sh path is required}
tmp=$(mktemp -d)
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT HUP INT TERM

awk '
  /^python3 - "\$RUN_DIR\/result\.json" "\$RUN_DIR\/observer\.jsonl"/ { inside=1; next }
  inside && /^PY$/ { exit }
  inside { print }
' "$proof" >"$tmp/ordinary-validator.py"
test -s "$tmp/ordinary-validator.py"

cat >"$tmp/result.json" <<'EOF'
{"schema":"geyserite.e2e-result-v1","v":1,"bedrock_protocol":2169,"scenario":"basic-actions","actions":["player_auth_input_x3","animate","interact","marker_command"],"passed":["spawn_contract","basic_actions","clean_hold_disconnect"]}
EOF

python3 - "$tmp/ordinary-validator.py" "$tmp/result.json" "$tmp" <<'PY'
# Table-driven vectors execute the extracted inline validator exactly as the
# ordinary Paper proof does. The fixture records only static event labels.
import json
import subprocess
import sys
from pathlib import Path

validator, result, tmp = map(Path, sys.argv[1:])
nonce = "ordinary-probe"
ordinary_events = (
    "paper_ready", "joined", "animation", "command_preprocess",
    "command_dispatch", "marker_sender_player", "marker_args_exact",
    "marker_nonce_valid", "marker_time_fresh", "marker",
)
ordinary_edges = (
    ("paper_ready", "joined"),
    ("joined", "animation"),
    ("joined", "command_preprocess"),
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
    observer = tmp / f"ordinary-{label}.jsonl"
    observer.write_text("".join(json.dumps(item, separators=(",", ":")) + "\n" for item in records))
    return subprocess.run(
        [sys.executable, validator, str(result), str(observer), nonce, "100"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    ).returncode

base = [record(name) for name in ordinary_events]
if run(base, "base") != 0:
    raise SystemExit("ordinary validator rejected its identity-free base contract")
deferred = [item for item in base if item["event"] != "animation"] + [record("animation")]
if run(deferred, "deferred-animation") != 0:
    raise SystemExit("ordinary validator rejected deferred animation")

for parent, child in ordinary_edges:
    inverted = [item for item in base if item["event"] != child]
    parent_index = next(index for index, item in enumerate(inverted) if item["event"] == parent)
    inverted.insert(parent_index, record(child))
    if run(inverted, f"inverted-{parent}-{child}") == 0:
        raise SystemExit(f"ordinary validator accepted inverted edge {parent}->{child}")

for missing in ordinary_events:
    omitted = [item for item in base if item["event"] != missing]
    if run(omitted, f"missing-{missing}") == 0:
        raise SystemExit(f"ordinary validator accepted missing event {missing}")

# This is a scope test, not a weaker identity check: ordinary success requires
# no Floodgate identity, while injecting it is rejected as out-of-contract.
# The separate Floodgate validator retains identity as mandatory.
if run(base + [record("floodgate_identity")], "foreign-floodgate-identity") == 0:
    raise SystemExit("ordinary validator accepted Floodgate-only identity evidence")
PY

printf '%s\n' 'ordinary Paper observer validator regression: PASS'
