package com.minekube.geyserite.e2e;

/** Standalone deterministic boundary test; it has no Paper API dependency. */
public final class MarkerClockTest {
    private MarkerClockTest() {}

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    public static void main(String[] args) {
        long now = 1_000_000;
        String boundary = Long.toString(now);

        check(MarkerClock.isFresh(now - 120_000, now, boundary), "stale exact tolerance must pass");
        check(!MarkerClock.isFresh(now - 120_001, now, boundary), "stale one millisecond beyond tolerance must fail");
        check(MarkerClock.isFresh(now + 120_000, now, boundary), "future exact tolerance must pass");
        check(!MarkerClock.isFresh(now + 120_001, now, boundary), "future one millisecond beyond tolerance must fail");
        check(!MarkerClock.isFresh(-1, now, boundary), "negative observation must fail");
        check(!MarkerClock.isFresh(now, -1, boundary), "negative local clock must fail");
        check(!MarkerClock.isFresh(now, now, "-1"), "negative boundary must fail");
        check(!MarkerClock.isFresh(now, now, "not-a-timestamp"), "malformed boundary must fail");
    }
}
