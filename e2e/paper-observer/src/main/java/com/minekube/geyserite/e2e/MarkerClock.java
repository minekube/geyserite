package com.minekube.geyserite.e2e;

/** Bounded, value-free freshness predicate for the synthetic marker record. */
final class MarkerClock {
    static final long SKEW_TOLERANCE_MS = 120_000;

    private MarkerClock() {}

    static boolean isFresh(long observedAt, long localNow, String notBeforeValue) {
        long notBefore;
        try {
            notBefore = Long.parseLong(notBeforeValue == null ? "0" : notBeforeValue);
        } catch (NumberFormatException ignored) {
            return false;
        }
        if (observedAt < 0 || localNow < 0 || notBefore < 0) return false;
        if (observedAt > localNow && observedAt - localNow > SKEW_TOLERANCE_MS) return false;
        return observedAt >= notBefore || notBefore - observedAt <= SKEW_TOLERANCE_MS;
    }
}
