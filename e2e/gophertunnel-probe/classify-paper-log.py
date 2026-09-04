#!/usr/bin/env python3
"""Reduce ephemeral Paper output to a fixed, privacy-safe diagnostic record.

The Paper process can report a rejected chat acknowledgement or a protocol
disconnect only in its ordinary log.  That log may also contain player data,
chat input, addresses, or exception text, so it must never become a CI
artifact or be copied to stdout.  This filter consumes its input as bytes and
emits exactly one record made from four fixed booleans.

The booleans mean that a fixed server diagnostic *was mentioned*, not that an
arbitrary player-controlled string was accepted as proof.  They are failure
triage hints only and cannot make a proof pass.
"""

import json
import sys


SCHEMA = "geyserite.paper-log-classifier-v1"
MAX_INPUT_BYTES = 4 * 1024 * 1024
CHUNK_BYTES = 4096

# These are server-side diagnostic fragments, deliberately lower-case ASCII
# and independent of the test's command, identity, address, or timestamp.
# Keep them specific: a generic "disconnect" match would turn the probe's
# expected final client close into a misleading command-failure signal.
CATEGORIES = {
    "last_seen_validation_mentioned": (
        b"last seen messages",
        b"lastseenmessages",
        b"message acknowledgement",
    ),
    "chat_validation_mentioned": (
        b"chat message validation",
        b"secure chat validation",
        b"signed chat validation",
    ),
    "protocol_disconnect_mentioned": (
        b"decoderexception",
        b"bad packet",
        b"invalid packet",
        b"protocol error",
    ),
}


def main() -> None:
    found = {name: False for name in CATEGORIES}
    trailing = b""
    consumed = 0

    while True:
        chunk = sys.stdin.buffer.read(CHUNK_BYTES)
        if not chunk:
            break
        consumed += len(chunk)
        if consumed > MAX_INPUT_BYTES:
            # Fail closed without reflecting a byte of the source log.
            raise SystemExit("Paper log classifier input limit exceeded")
        window = (trailing + chunk).lower()
        for name, fragments in CATEGORIES.items():
            if not found[name] and any(fragment in window for fragment in fragments):
                found[name] = True
        # The longest reviewed fragment is shorter than this, so a boundary
        # split cannot hide it. No raw bytes are retained after the next read.
        trailing = window[-64:]

    print(
        json.dumps(
            {"schema": SCHEMA, "v": 1, "scanned": True, **found},
            separators=(",", ":"),
        )
    )


if __name__ == "__main__":
    main()
