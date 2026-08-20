#!/bin/bash
# Regression test: verify Geyserite sends the `minecraft:brand` plugin message to the
# Java server during the real login-finish flow.
#
# Context: `JavaLoginHandler::handle_login_finished`
# (crates/geyserite-core/src/network/java_login_handler.rs) reimplements Java Geyser's
# LOGIN -> CONFIGURATION transition (see JavaLoginFinishedTranslator.java) inline,
# rather than delegating to the equivalent (previously unreachable) Rust translator at
# crates/geyserite-core/src/translator/protocol/java/login_finished.rs. That translator
# calls `session.send_brand()`; the inline reimplementation had been missing that call,
# silently dropping the `minecraft:brand` plugin message that Java Geyser always sends
# right after switching to CONFIGURATION. Server-side logic that gates on client brand
# (anti-cheat, Geyser-detection plugins, etc.) would never see anything from Geyserite.
#
# This script runs the real login flow end-to-end via converge.sh --mock (the project's
# established, working join-verification method - see e2e/CLAUDE.md and the root
# CLAUDE.md's "Automated Convergence Loop" section), then inspects Geyserite's own
# packet-send trace log for concrete wire-level evidence that the brand packet was
# actually transmitted: the Configuration-phase ServerboundCustomPayloadPacket
# (packet id 0x02) whose encoded bytes contain the "minecraft:brand" channel string.
#
# Why not the crates/geyserite-test-harness golden-file replay test? That path
# currently fails before ever reaching Login-Finished: replaying the recorded golden
# Bedrock Login packet trips Geyserite's `xuid.is_empty() || display_name.is_empty()`
# guard in crates/geyserite-core/src/network/handler.rs (session closes with
# "geyser.network.remote.invalid_xbox_account"). That is a separate, pre-existing bug
# in the golden-file/JWT-parsing path, unrelated to send_brand() - out of scope here.
#
# Exit codes:
#   0 = PASS  (converge.sh succeeded AND the brand packet was observed on the wire)
#   1 = FAIL  (converge.sh failed, or the brand packet was never sent)
#
# Usage:
#   bash e2e/auto-client/verify-brand.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
GEYSERITE_LOG="$SCRIPT_DIR/geyserite-stdout.log"

echo "--- Running converge.sh --mock (real Geyserite binary, real login flow) ---"
if ! bash "$SCRIPT_DIR/converge.sh" --mock; then
  echo ""
  echo "FAIL: converge.sh --mock did not succeed - cannot verify login-finish behavior."
  exit 1
fi

echo ""
echo "--- Checking Geyserite's own trace log for the minecraft:brand plugin message ---"

if [ ! -f "$GEYSERITE_LOG" ]; then
  echo "FAIL: Geyserite log not found at $GEYSERITE_LOG"
  exit 1
fi

# 1. The explicit success-path debug log inside GeyserSession::send_brand()
#    (crates/geyserite-core/src/session/session.rs).
HAS_DEBUG_LOG=false
if grep -q "Sent brand packet to Java server" "$GEYSERITE_LOG"; then
  HAS_DEBUG_LOG=true
fi

# 2. Direct wire-level evidence: the generic per-packet send trace
#    (crates/geyserite-core/src/network/downstream.rs::run_send_task) for the
#    Configuration-phase ServerboundCustomPayloadPacket (packet id 2 / 0x02) whose
#    encoded bytes contain the "minecraft:brand" channel string
#    (hex: 6D,69,6E,65,63,72,61,66,74,3A,62,72,61,6E,64).
HAS_WIRE_EVIDENCE=false
if grep -E "JAVA SEND\] PacketID=2 \(0x02\).*6D, 69, 6E, 65, 63, 72, 61, 66, 74, 3A, 62, 72" "$GEYSERITE_LOG" >/dev/null; then
  HAS_WIRE_EVIDENCE=true
fi

echo "  send_brand() success log present:        $HAS_DEBUG_LOG"
echo "  wire bytes for 'minecraft:brand' present: $HAS_WIRE_EVIDENCE"

if [ "$HAS_DEBUG_LOG" = true ] && [ "$HAS_WIRE_EVIDENCE" = true ]; then
  echo ""
  echo "========================================="
  echo "  PASS - Geyserite sent minecraft:brand"
  echo "========================================="
  exit 0
fi

echo ""
echo "========================================="
echo "  FAIL - minecraft:brand was NOT sent"
echo "========================================="
echo ""
echo "This means send_brand() is not being invoked (or not succeeding) during the real"
echo "login-finish flow. Check crates/geyserite-core/src/network/java_login_handler.rs"
echo "handle_login_finished() for a call to self.session.send_brand() after the"
echo "CONFIGURATION state transition."
echo ""
echo "--- Relevant Geyserite log lines around login-finish ---"
grep -n "LoginAcknowledged\|CONFIGURATION\|brand\|JAVA SEND" "$GEYSERITE_LOG" | tail -20 || true
exit 1
