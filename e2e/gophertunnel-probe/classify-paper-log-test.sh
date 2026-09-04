#!/bin/sh
# Regression vectors for the Paper-log reducer. It must emit only its bounded
# record; fixture strings model untrusted log content and are never echoed.
set -eu

classifier=${1:?classifier path is required}
expected='{"schema":"geyserite.paper-log-classifier-v1","v":1,"scanned":true,"last_seen_validation_mentioned":false,"chat_validation_mentioned":false,"protocol_disconnect_mentioned":false}'
output=$(printf '%s\n' '[server] ordinary startup without a classified diagnostic' | python3 "$classifier")
[ "$output" = "$expected" ]

expected='{"schema":"geyserite.paper-log-classifier-v1","v":1,"scanned":true,"last_seen_validation_mentioned":true,"chat_validation_mentioned":true,"protocol_disconnect_mentioned":true}'
output=$(printf '%s\n' 'LAST SEEN MESSAGES rejected' 'secure chat validation failed' 'DecoderException: arbitrary detail must not escape' | python3 "$classifier")
[ "$output" = "$expected" ]

# Match fragments split across input chunks and keep the source line private.
output=$(python3 - <<'PY' | python3 "$classifier"
import sys
sys.stdout.buffer.write(b"x" * 4090 + b"message acknowledgement")
PY
)
[ "$output" = '{"schema":"geyserite.paper-log-classifier-v1","v":1,"scanned":true,"last_seen_validation_mentioned":true,"chat_validation_mentioned":false,"protocol_disconnect_mentioned":false}' ]

if python3 - <<'PY' | python3 "$classifier" >/dev/null 2>&1
import sys
sys.stdout.buffer.write(b"x" * (4 * 1024 * 1024 + 1))
PY
then
  printf '%s\n' 'classifier accepted oversized input' >&2
  exit 1
fi

printf '%s\n' 'Paper log classifier regression: PASS'
