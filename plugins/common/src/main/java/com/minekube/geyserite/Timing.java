package com.minekube.geyserite;

import java.time.Duration;

/**
 * How long the plugin waits for what.
 *
 * @param shutdown until a Geyserite that was asked to stop is killed. It needs less than ten seconds itself
 * @param pause before the first new start after a crash. Each time it is twice as long
 * @param longestPause but not longer than this
 * @param stable after this time, the next crash counts as the first one
 * @param startAttempts how often a start may fail. The port can still belong to the one before for some seconds
 * @param crashes how many in a row are too many
 */
record Timing(
        Duration shutdown, Duration pause, Duration longestPause, Duration stable, int startAttempts, int crashes) {
    static final Timing USUAL =
            new Timing(Duration.ofSeconds(15), Duration.ofSeconds(1), Duration.ofMinutes(1), Duration.ofMinutes(10), 4, 10);

    /** After the first failure it is 1. */
    Duration pauseAfter(int failures) {
        Duration pause = this.pause.multipliedBy(1L << Math.min(failures - 1, 20));
        return pause.compareTo(longestPause) > 0 ? longestPause : pause;
    }
}
