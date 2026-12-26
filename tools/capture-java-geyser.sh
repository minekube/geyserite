#!/usr/bin/env bash
set -euo pipefail

echo >&2 "disabled: the legacy Java capture persists raw packet and identity data"
echo >&2 "see crates/geyserite-debug/README.md; a reviewed trace-v2 Java writer is required"
exit 78
