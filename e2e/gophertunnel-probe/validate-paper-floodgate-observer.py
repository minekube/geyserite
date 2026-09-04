#!/usr/bin/env python3
"""Validate bounded Paper/Floodgate observer evidence without retaining input data."""

import collections
import json
import sys
import time


REQUIRED_EVENTS = (
    "paper_ready",
    "joined",
    "floodgate_identity",
    "animation",
    "command_preprocess",
    "command_dispatch",
    "marker_sender_player",
    "marker_args_exact",
    "marker_nonce_valid",
    "marker_time_fresh",
    "marker",
)
OPTIONAL_EVENTS = {"interact"}
ALLOWED_EVENTS = set(REQUIRED_EVENTS) | OPTIONAL_EVENTS
# This is the Floodgate contract: identity is a mandatory downstream fact.
# BedrockAnimateTranslator intentionally defers a Java arm swing by half a
# tick while command forwarding is immediate, so the two branches have no
# total order. Preserve all exactly-once requirements and causal edges only.
FLOODGATE_EVENT_PARENTS = {
    "joined": ("paper_ready",),
    "floodgate_identity": ("joined",),
    "animation": ("floodgate_identity",),
    "command_preprocess": ("floodgate_identity",),
    "command_dispatch": ("command_preprocess",),
    "marker_sender_player": ("command_dispatch",),
    "marker_args_exact": ("marker_sender_player",),
    "marker_nonce_valid": ("marker_args_exact",),
    "marker_time_fresh": ("marker_nonce_valid",),
    "marker": ("marker_time_fresh",),
}
EXPECTED_RESULT = {
    "schema": "geyserite.e2e-result-v1",
    "v": 1,
    "bedrock_protocol": 2168,
    "scenario": "basic-actions",
    "actions": ["player_auth_input_x3", "animate", "interact", "marker_command"],
    "passed": ["spawn_contract", "basic_actions", "clean_hold_disconnect"],
}
CLOCK_SKEW_TOLERANCE_MS = 120_000


def fail(message: str) -> None:
    raise SystemExit(message)


def marker_time_is_fresh(observed_at: int, not_before: int, local_now: int) -> bool:
    """Accept only a bounded Paper/runner wall-clock difference."""
    if observed_at < 0 or not_before < 0 or local_now < 0:
        return False
    if observed_at > local_now and observed_at - local_now > CLOCK_SKEW_TOLERANCE_MS:
        return False
    return observed_at >= not_before or not_before - observed_at <= CLOCK_SKEW_TOLERANCE_MS


def parents_observed(event: str, seen: set[str]) -> bool:
    return all(parent in seen for parent in FLOODGATE_EVENT_PARENTS.get(event, ()))


def main(result_path: str, observer_path: str, nonce: str, login_not_before: str) -> None:
    if json.load(open(result_path)) != EXPECTED_RESULT:
        fail("synthetic scenario contract failed")

    try:
        minimum_timestamp = int(login_not_before)
    except ValueError:
        fail("invalid marker freshness boundary")
    local_now = time.time_ns() // 1_000_000

    events = [json.loads(line) for line in open(observer_path) if line.strip()]
    counts: collections.Counter[str] = collections.Counter()
    seen: set[str] = set()
    for event in events:
        if (
            event.get("schema") != "geyserite.paper-observer-v1"
            or event.get("v") != 1
            or event.get("event") not in ALLOWED_EVENTS
        ):
            fail("unsafe observer record")
        if event["event"] == "marker":
            if (
                set(event) != {"schema", "v", "event", "nonce", "observed_at_unix_ms"}
                or event.get("nonce") != nonce
                or type(event.get("observed_at_unix_ms")) is not int
                or not marker_time_is_fresh(event["observed_at_unix_ms"], minimum_timestamp, local_now)
            ):
                fail("marker was not fresh")
        elif set(event) != {"schema", "v", "event"}:
            fail("identity-bearing observer record")
        name = event["event"]
        counts[name] += 1
        if counts[name] > 1:
            fail("required Paper/Floodgate events were not observed exactly once")
        if not parents_observed(name, seen):
            fail("observer progression was out of order")
        seen.add(name)

    if (
        any(counts[event] != 1 for event in REQUIRED_EVENTS)
        or counts["interact"] > 1
    ):
        fail("required Paper/Floodgate events were not observed exactly once")
    print(
        json.dumps(
            {
                "schema": "geyserite.synthetic-floodgate-v1",
                "v": 1,
                "result": "pass",
                "events": list(REQUIRED_EVENTS),
            },
            separators=(",", ":"),
        )
    )


if __name__ == "__main__":
    if len(sys.argv) != 5:
        raise SystemExit("usage: validate-paper-floodgate-observer.py RESULT OBSERVER NONCE NOT_BEFORE")
    main(*sys.argv[1:])
