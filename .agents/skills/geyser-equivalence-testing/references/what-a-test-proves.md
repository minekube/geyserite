# What a test proves, and how tests have fooled us

## What each one can see

| Test | Proves | Can't see |
| --- | --- | --- |
| Unit test | what you thought of | that you misread Java |
| Codec with bytes of the Java libraries (`java_vectors.rs`, `cloudburst.rs`) | order, type and version of each field | a mistake that reading and writing share, how a number is rounded before it is written |
| Oracle, `tools/java-oracle` | the same answer as the class of Java, for hundreds of thousands of random questions | questions that nobody asks, real logins, custom blocks, the time between packets, questions that Java answers with an exception |
| `--test live` | that a player can do it on a real Paper server | that the real game accepts it |
| `--test compare` | the same packets as the Java Geyser for the same scene | what the scene doesn't do, what the player does |
| `--test hostile`, `--test decoding` | that others don't notice a bad client or server | whether the good case is right |
| Real client | that it looks and feels right | everything that you didn't look at |

A stored answer is only as good as its comparison. Before you trust a new test of this kind, **put a mistake in**: move
a teleport by 5 blocks, swap two fields, drop a call. It has to be red. This was worth it each time:

- 7 of 8 topics of the first oracle said "the same" without having compared anything.
- 19 packets counted as equal with their bytes in any order.
- One line in the list of known differences switched off everything that began like it.
- The hostile clients never finished the login, so all later phases tested the same early end.

A known difference has the exact place, a reason and a number, and one that nothing needs is an error.

## Tests that depend on the load

They pass alone and fail on a busy machine, or the other way round. A runner of CI can stand still for 100 ms at any time.

- **Measure the time of your thread, not of the clock:** `crate::test_time::thread_time()`. A test of large teams failed only
  because other tests ran beside it.
- **Hold the clock** with `#[tokio::test(start_paused = true)]`, but only once connections are open. Real sockets go on
  with real time: a test waited 10 s, because the next tick of its RakNet connection was always overdue.
- **Read the time the way the test can hold.** A second click counts as repeated within 110 ms. With the clock of the system, a
  pause of the machine made it a new click.
- **Wait for the event, not for a time.** Click after the server has told all items, open a chest after the last one is gone.
- **Don't take the client's own guess for the word of the server.** A client takes one banner away as soon as it weaves, so
  "wait until one is left" was over at once. Then Paper repeated the two from before, as it does when a button of a loom
  or a stonecutter is pressed, and the next click took two. Wait for the packet that says it (`told` in `client/items.rs`).
- **Never block the only thread of a runtime.** The end of a session waited for a task that the same thread had to drop.
- **Ports:** take one that is free for TCP and UDP. Free for UDP alone failed 2 of 25 times.
- **Shared tables are shared by all tests.** "1,000 mobs need no more than the list" failed in 19 of 20 runs, as another test had
  made the same mobs. Use values that no other test has, or a process of its own.

Repeat a repaired test at least 40 times, also while something else builds. If one is red and "that is known", find the
cause: a flaky test hides the next real one.

## Servers and clients of tests are not real ones

- **Random blocks** are 3 to 4 times as large as real terrain, also after packing, and 3.5 times as slow to translate.
- **Missing light:** chunks of the memory test had no light and no heights, about 16 KB less for each on the wire. All
  jumps in memory that were measured with them were too small.
- **A changed format:** since 26.4 a section has 4,096 biomes, not 64. The benchmark still wrote 64, so every chunk was
  lost, and its numbers for chunks were those of nothing. Check that the chunks arrived before you believe a number.
- **Everybody at one place:** all test clients stood in block 8, 8 of the first chunk, so most mobs and block changes hit nothing.
- **All in step:** 100 players who cross a chunk border in the same tick are a peak that no server has. Measure it, but
  not as the normal case.
- **A scenario that fails disturbs the next ones.** `every_block` only took its blocks away at the end, so after a failure water and sand fell
  to where `end_portal` lets a player come home, and geyserlite seemed to be wrong twice. Clean up in both cases, and play a failure alone before you
  call it somebody's fault.
- **Our own client is patient.** It accepts what the game refuses, so the last word is the real one.

## A test has to fail without the fix

Undo the fix and run it. Name in the report what you ran and what you only read. "Read, not run" is fine, a claimed run is not.
