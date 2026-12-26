# How to measure

## Which tool for which question

| Question | Tool |
| --- | --- |
| What does a player cost, down to single allocations? | `cargo bench -p geyserite-core --bench session_load -- --sessions 10 --groups`, `--owners` names who holds it, `--allocations` who asks for it |
| What do other players cost (list, scoreboard, advancements)? | `cargo bench -p geyserite-core --bench player_memory` |
| How many players fit into a container? | `e2e/memory.sh --players 10,50,100 --worlds 20`, on Linux with Docker |
| How high are the peaks? | the same with `--peaks 60`, far clients with `--distance 100` |
| How does it do on a real server? | `cargo run --release -p geyserite-test-harness --example swarm`, `--tap` for the time of each step |
| What does the running program do? | `geyser profile stats`, `heap` and `cpu 30` in its console, or `GEYSER_PROFILING_PORT` |

`--chunks <folder>` takes real `.mca` files. Use it for everything about chunks.

## Which number counts

- **In a container: `memory.current` minus `file`** (and the kernel's part), as this is what can't be given back. `anon` alone was
  too small by up to 25 MB, because half empty pages of 16 KB stay charged.
- **Then look at the files as well.** The code of the program counts to the limit and is read again if there is no room. A run
  with 60 MB looked healthy, had no OOM kill, and hung with 8 players: the kernel read 176 GB of our own code from the disk in
  75 s. A run has only passed if few pages were read again (`workingset_refault_file` in `memory.stat`).
- **Empty the page cache before a run.** What an earlier container with the same image has read is not charged to the next
  one. Eight runs "fit into 60 MB" with up to 28 MB of program for free.
- **RSS says little.** It has shared pages in it, and leaves out what the kernel holds for us. On macOS use
  `footprint -p <pid>`. The process of a benchmark says nothing: it had -7.6 to 4.2 MB "per player" in four runs of the same
  code, only its heap is exact.
- **What is there once isn't per player.** Heap with 100 players minus the start, divided by 100, had 37 KiB "rest" and 21 KiB
  "registries" in it. Most of that is loaded once, by the first player. Measure with 10 and with 100.

## So that a number is true

- **Heap and allocations are exact, times are not.** On a shared machine the same run took twice as long. Take allocations first,
  then processor time (`thread_time`), and the time on the clock last.
- **Runs in turns:** old, new, new, old. The second one always looked worse in one series, until the order was turned around.
- **Real data.** Random chunks need 3 to 4 times as much, and light was missing in the packets. See
  [servers of tests](../../geyser-equivalence-testing/references/what-a-test-proves.md#servers-and-clients-of-tests-are-not-real-ones).
- **Look at what else is in the process.** Counting allocations took a third of the processor time of the benchmark, as all threads
  wrote the same counter, and making the server's packets most of the rest.
- **Is it us at all?** "36 of 805 walks took more than 7 s" was the test client that got no processor. Put `--tap` between
  proxy and server: the proxy needed 0.18 ms for a step.
- **All 100 players on one server** see each other. Locator bar and player list are far too large then.
- **Check that the run happened.** A comparison of two zlib libraries was a copy of old files, because the runs had ended
  at a lock. Delete results before a run, and let the script fail loudly.
- **One run is a hint.** Write "one run" next to it.

## Building for it

`CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16` builds much faster. Use the same for both sides, and say so.
[docs/building.md](../../../../docs/building.md) has the rest. Never change the crates while a build runs from the same folder.
