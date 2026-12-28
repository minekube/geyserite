# Benchmarks: Geyserite, Geyser and geyserlite

The original Geyser Standalone (Java), [geyserlite](https://github.com/minekube/geyserlite) (the same Java, compiled to a program
with GraalVM) and Geyserite (Rust) do the same work in the same container, and everything is measured from outside. Then they
let the same players do the same things on a real server. One command runs all of it, on Linux or a Mac:

```bash
benchmarks/compare.sh --quick    # a trial of a few minutes, once the images are built. Not for publishing
benchmarks/compare.sh            # everything. The same command goes on after an interruption
```

It needs Docker with cgroup v2, 12 processors (the proxy, the players and ViaProxy get 4 each), 16 GB, and [Bun](https://bun.sh).
It builds Geyserite and the players from this checkout, and downloads the others as they were released, with a checksum.
The parts can also be used alone:

```bash
cd benchmarks && bun install
bun run.ts                       # measures all of it
bun run.ts scene --rounds 1      # one part: scene, start or limits
bun run.ts --geyserite <image or Linux binary> --commit <hash>     # other sources of Geyserite
bun scenes.ts                    # plays the scenarios, see below
bun show.ts                      # the newest results as tables
```

`bun run.ts --help` has the other options. On a rented Debian or Ubuntu, `server.sh "<what the machine is>"` installs what is missing and measures as a
service, so it survives a lost connection and a restart.
Two runs at the same time spoil each other, so the second one doesn't start. If other measurements use the same Docker, `--not-with` waits for
their containers, and `--stops-for` also stops a run in which one appears, keeps nothing of it and repeats it. `--yields-to`
does the same for a file that somebody who waits touches every few seconds. Everything it creates in Docker has the prefix
`geybench-` and is removed at the end, except for the images.

**It goes on after an interruption.** Every run is written at once, and the same command with the same file (`--out`) only measures what is
missing. A file takes no runs with another machine, limit, image, command or harness.

**What it measures by default**, the most important first: the smallest memory limit for 100 and for 20 players (3 times), memory and processor
time with 20 and 100 players (3 times), how fast they start (3 times), all in the ordinary scene, and the heavy scene once with 100 players,
without `java` to save time. `compare.sh` plays the scenarios before the heavy scene. Whoever stops after the second part has a complete file, only without the starts. More players, rounds,
transports or minutes are options. The first search for the limits takes almost two hours alone, as each of them is tried with many sizes of
the heap. So do it before, with one round, and give its file to the real one, which then only tries the best size and those next to it.
`compare.sh` does that:

```bash
bun run.ts limits --scenes ordinary --rounds 1 --out results/tries/limits.json
bun run.ts --limits-from results/tries/limits.json --final
```

## The measurement of 2026-12-28

On a Hetzner CCX43, with 16 processors of a shared AMD EPYC. The files begin with `results/2026-12-28-linux-x86_64`. **`bench/2026-12-28` in them is the commit `25b3f006e`.**
Its proxy is the one of 36c5e6898 on `main`: between the two, only `benchmarks`, the test players and a benchmark of `cargo bench` differ.

What the tables don't say:

- **geyserlite as it is released loses players with 20 of them already.** Its log says `java.lang.OutOfMemoryError: Garbage-collected heap size exceeded`: the heap may
  have 256 MiB, whatever the container has.
- **With a larger heap it holds 20 players, but not 100 in 2048 MB**, with no size of the heap from 35 to 85 %. Small ones are full, and with large ones the system ends it, as its collector
  copies the heap and needs the room twice. Two controls, one try each and not in the files, say that this is due to the native image: the same Geyser 2.12.2 on a JVM with G1 kept all 100 in the same 2048 MB through the same
  ViaProxy, and geyserlite kept them in 4 GB with half of it for the heap.
- **The heavy scene ran three times here**, as its round trips of Geyser are too striking for one run. They were alike: medians of 606, 705 and 698 ms. That is a queue and not the speed of Geyser,
  as it used all of its 4 processors and waited for them in 83 % of the time.
- **Its forms arrive empty**, as the native image lacks the metadata with which Gson creates their parts. The same Geyser on a JVM, through the same ViaProxy, passes all of these scenarios.
- **Geyser needs a large heap for 100 players.** About 900 MB of it are in use in our scene. With SerialGC and half of 2048 MB for the heap, it only collected garbage, so `java-tuned` has G1.
- **One scenario of ours disturbed another one:** `blocks::every_block` failed with geyserlite, as it has to with Java 26.3, and left its blocks where `adventures::end_portal` lets a player come home. That failure is not counted
  (`our_fault`). The scenario cleans up now, also when it fails.

**How long it took:** the search for the limits 1 hour 40 minutes, then the limits, scenes and starts about 3 hours, the scenarios 1 hour, and a round of the heavy scene 20 minutes.
That is a bit more than 6 hours for `compare.sh`, after the images are built.

## What is compared

| `system` | What it is |
|---|---|
| `geyserite` | The image as it is released, with its health check, which counts too |
| `java` | Geyser 2.13.0-b1358 as it is downloaded, the build that Geyserite is a port of, started with [the documented command](https://geysermc.org/wiki/geyser/creating-a-startup-script): `java -Xms1024M -jar Geyser-Standalone.jar` |
| `java-tuned` | The same jar with a collector, a share of the memory for the heap, compact object headers and an AOT cache from an earlier run, which makes the start faster. `bun run.ts scene --systems tries --out results/tries/<name>.json` compares SerialGC, G1 and ZGC with 25, 50 and 75 % heap each. The flags here are those that came out best there |
| `geyserlite` | The image of [geyserlite 0.7.15](https://github.com/minekube/geyserlite/releases/tag/v0.7.15) as it is released, with its heap of at most 256 MiB, through ViaProxy |
| `geyserlite-tuned` | The same with `-Xmx0 -XX:MaximumHeapSizePercent=50`: a share of the memory for the heap, as `java-tuned` has. Its collector can't be chosen, as that is decided when it is built |
| `java-of-geyserlite` | Only with `--systems` and in the scenarios: Geyser 2.12.2-b1351, which geyserlite is made of, on a usual JVM with the flags of `java-tuned`, also through ViaProxy. What geyserlite has in common with it is not from GraalVM |

**geyserlite speaks another Java version.** Its newest release is made of Geyser 2.12.2-b1351, which only knows Java 26.3, and the servers here speak
26.4.1, as Geyserite and Geyser do. So [ViaProxy](https://github.com/ViaVersion/ViaProxy) 3.5.1 translates between geyserlite and the servers, in a container of its own,
as somebody would have to do who uses that release today. What that means:

- The memory and the processor time of ViaProxy are **not** in the numbers of geyserlite, although it doesn't work here without it.
- Its **time is** in the round trips, the joins and the first player of geyserlite. So these are worse than those of geyserlite alone, and only good to
  compare `geyserlite` with `geyserlite-tuned` and `java-of-geyserlite`. `through` in the results says who has it.
- Memory, processor time and smallest limit are what geyserlite needs for the same players, mobs and chunks, in the packets of 26.3.

All of them speak the newest Bedrock version that all know, 26.71. Java runs on Eclipse Temurin 25,
the current version with long-term support. **The Java images are our own**, as Geyser is only a jar: another base would make them smaller, so compare
`program` and not `image`. `systems` in the results has versions, commits, where they are from, images and complete commands.
All read the same `config.yml`. Three settings in it are not the defaults, for all of them: no Xbox login and no rate limit, as the
players are simulated and share an address, and `forward-player-ping`, as the round trip would end at the proxy without it.

## Two scenes

| `scene.name` | Mobs around each player | Which one it is |
|---|---|---|
| `ordinary` | 40, each moves in every third tick, as often as a real server sends it | The one to talk about. `results/<date>-<machine>.json` |
| `heavy` | 40, each moves in every tick, the traffic of 120 mobs | To see what happens under load. `results/<date>-<machine>-heavy.json` |

Nothing else differs. The heavy one is an extra: it runs once, so nothing is known about its spread, and without starts and limits. Each has a file of its own.

## What happens

- **The players** are the test clients of `crates/geyserite-test-harness`. They log in encrypted and compressed over RakNet or NetherNet, with
  skins as the game makes them, load 289 chunks and walk back and forth, so chunks come and go. They join one after the other. They answer to a keep-alive
  packet at once, where the game waits for its next tick, as this pause would be most of the round trip.
- **The chunks** are real: `world.ts` lets the server of Mojang generate 1296 of them once, always with the same seed (with that you accept the
  [EULA of Minecraft](https://aka.ms/MinecraftEULA)). More places are needed than that, so they come again turned and mirrored. They are sent with their light and heights, but without block entities.
- **The Java servers** are simulated by the same program, so that all proxies get the same packets: five players
  in each world, 40 mobs around each, blocks, scoreboards and a player list of 90 others.
- **The containers** have the same limits: 4 processors and 2048 MB without swap, if nothing else is said. Before the first
  run each proxy runs once, so that it has its downloads. They have internet as usual: Geyser gets the public keys for logins
  from Microsoft at its start and lets nobody in without them. Only the server for skins is cut off, as the skins are invented.
- **20 and 100 players** come one after the other into the same container, and each number is a scene for itself in `runs`. If a proxy loses some
  of the 100, this scene is not in the numbers, but the one with 20 is. `runs` has both, with the reason.
- **The page cache:** before each scene, the files of the image and of the folder are taken out of the memory of the machine. Otherwise what an
  earlier container has read would be missing in the numbers and in the limits, for Geyserite up to 28 MB.
- **The warm-up:** the first 20 players walk for more than 5 minutes, and only the 30 seconds after that count, as a JVM compiles most of its
  code when the first players come. When the others have joined, everybody walks for 35 seconds before the next 30 count. `cpu_by_step` has the
  processor time of all of these steps, and `settled` says whether the last two differ by less than 5 %. `join_median` of
  the first 20 is without a warm-up.
- **The start:** the clients have loaded their world before the proxy starts, and try to join as soon as it answers.
- **The order** changes with every round. There are at least three, and all results have the median, the lowest and the highest.

## What the numbers mean

MB are 1,000,000 bytes everywhere, also in the limits.

| `metric` | Meaning |
|---|---|
| `memory_idle`, `memory_playing`, `memory_left` | Memory of the container as `docker stats` shows it, without the files that the kernel can drop. Median of the seconds in which everybody walks, and of the last 5 of 15 seconds before the first player came and after all left |
| `smallest_limit` | The smallest container that is enough in every round, see below. This is the number for a headline, together with the number of players |
| `cpu_per_player_second` | Processor time of the container while everybody walks, for one player in one second |
| `round_trip_median`, `round_trip_p99` | From the Java server through the proxy to the client and back again: a keep-alive packet, twice a second for each player. It goes through the proxy twice, and the simulated client is in it as well. Missing if the clients had too little processor time themselves (`clients_held_back` over 5 %) |
| `join_median` | From the first packet of a client until it stands in the world. It includes the work of the client. The first 20 come to a proxy that has just started, the other 80 to one that has run for more than 5 minutes, which helps a JVM. So don't compare the two |
| `ready`, `first_player` | From the start of the container until the proxy answers to a ping, and until the first player stands in the world. `first` starts with an empty folder and internet, `later` has the downloads of an earlier run and its files in memory, as after a restart |
| `program`, `image`, `image_download` | The binary or the jar, the files of the whole image, and these with gzip |

**When a limit is enough.** That nothing crashes is not a proof: with too little memory Linux drops pages of the program and reads them from
the disk again and again, and a JVM collects garbage all the time. Both still run, but hardly answer. So all of this has to be true:

1. All players join one after the other, get their chunks, walk for 50 seconds and stay. The rest is about the last 20 of them.
2. In these seconds not more than 250 pages of files (1 MB) per second are read again (`workingset_refault_file`).
3. The median of the round trips is at most twice the one of the same short run with 2048 MB, plus 20 ms.
4. The system didn't end anything.

This has to be true in all three rounds with the same flags, and all flags that may help are tried before a limit counts as too small. If not even
2048 MB are enough, the results have no number for it. With `--limits-from`,
these are only the size of the heap that was best in the earlier file and those next to it, with both collectors, and with and without the AOT cache.
Every try is in `runs`.

**The heap of Java decides much of its number,** and that of geyserlite as well. A JVM takes the heap that it is allowed to have before it cleans up properly, so
`memory_playing` of `java` says more about `-Xms1024M` than about what Geyser needs. That is why there is `java-tuned`, and why the smallest limit
is the fairer number: it is tried with 15 to 85 % of the limit for the heap, in steps of 10 (the earlier file has that search), with G1 and with SerialGC, then also without the AOT cache, which is a large file, and the best of
them counts (`flags`). If a heap was too large for its container, larger ones are not tried with this limit, and if it was too small, smaller ones are not. The heap of `java` is 1024 MiB whatever the limit is, so its limit is mostly this flag as well. Its other parts (classes, compiled code) hardly depend on flags.

**The memory of the kernel.** Sockets, page tables and stacks count for the limit of a container. The kernel of OrbStack
doesn't count them (`kernel_memory_is_counted`). There they are calculated in `images/watch.sh`, are in all memory numbers and
also stand alone as `kernel_mb`. The smallest limits are too good by about this amount there, for all of them.

## The scenarios

The 116 [scenarios](../e2e/README.md#whole-sessions-on-a-real-server) of `crates/geyserite-test-harness/tests/live`: simulated players join a real Paper server, build, trade, ride and
die, and look at every block, item and entity. `scenes.ts` plays the same ones through `geyserite`, `java`, `geyserlite` and `java-of-geyserlite`, each with a new
Paper server of its own, in the container of the players. A scenario that fails is played again with a proxy that has just started, up to
three times, and has passed if it passes once. That is the same for all, and `passed_later` has those that needed it.

**They were written for Geyserite, so a failure of another proxy is not its fault before somebody has looked at it.** [known.ts](known.ts) has what came out of that, for each
scenario and what it said. If it says something else one day, somebody has to look again. The verdicts:

| `verdict` | Who is the reason |
|---|---|
| `proxy` | It does something wrong that a player can notice |
| `only_geyserite` | The scenario asks for something that only Geyserite has or promises |
| `too_strict` | The scenario is stricter than a real client, or nobody knows whether the real game ever does what it does |
| `our_fault` | The scenario is wrong, or an earlier one disturbed it |
| `java_version` | It speaks Java 26.3 and not 26.4, or ViaProxy changes something on the way. Those who use that release have it as well |
| `unknown` | Nobody has looked at it yet |

`fair` has the numbers without `only_geyserite`, `too_strict`, `our_fault` and `java_version`, and only these are in the README of the repository. That Geyserite passes all of them says that its own tests pass, and nothing more.

The results are in `results/<date>-<machine>-scenes.json`, explained in [outcomes.ts](outcomes.ts), and what the proxies and the players said is in `results/logs/`.
They become `final` when all were played, and nobody has to look at a failure of `systems` anymore: `bun scenes.ts --judge <file>` writes the verdicts of today into it.

## The format of the results

`results/<date>-<machine>.json`, checked and explained in [results.ts](results.ts). For a table or a chart, `summary` is enough:

```json
{ "metric": "memory_playing", "unit": "MB", "system": "geyserite", "transport": "raknet", "players": 100, "median": 0, "min": 0, "max": 0, "runs": 3 }
```

`runs` has every single run with its time and the load of the machine, also those that failed. **Only publish numbers of a file with `"status": "final"`.**
A `trial` is one with too few runs or a busy machine.
`--final` is only a wish: the status becomes `final` if the commits of everything are known and clean, everything has at least three runs (one in the heavy scene), and the load was never higher than the machine has
processors. With it, `run.ts` waits for a quiet machine and repeats a run in which it was busy. After the third time it ends, and the same command goes on
later. `run.ts` and `show.ts` list what is missing.

## What belongs beside each number

| Number | Beside it |
|---|---|
| All | Simulated players and how many, which scene, the date, the machine and that it is a virtual one on a Mac, the processors, the versions, "median of N runs (lowest - highest)", a link to the file |
| `smallest_limit` | "All players stay, and the round trip is at most twice as long." The heap that was best. Never `java` without `java-tuned` |
| `memory_*` | "With 2048 MB available. A JVM uses the heap that it may have." Never `java` alone, as most of it is its `-Xms1024M` |
| `cpu_per_player_second` | For how long it had run. |
| `round_trip_*` | "Twice through the proxy, without a network, with `forward-player-ping`, which is off by default". Those of `java` as well if they are better than those of `java-tuned`: its collector is another one |
| `join_median` | With 100 players: "the proxy had run for more than 5 minutes". Never next to the one of 20 |
| `ready`, `first_player` | Empty folder or restart, and whether with an AOT cache |
| `program` | "Without the JRE" |

No "N times faster" from a scene in which one of them lost players or was held back by its processors (`held_back`): then the round trip is a
queue, and not a speed. `show.ts` lists these scenes, and writes "1 of 3 runs" beside a number if some are missing.

## What this doesn't tell

- With fewer processors a JVM has a harder time, as it needs them for compiling and for garbage as well.
  `--cpus 2 --out results/<name>.json` measures that, in a file of its own.
- The players are simulated. They walk, but don't fight, build, open chests or use forms, and nobody uses Floodgate.
- The servers are simulated too. A real server sends more kinds of packets, and its chunks repeat less.
- Everything runs on one machine, so there is no real network with its delay and losses.
- Geyserite and its test clients come from the same authors and share their code for the packets of Bedrock.
- All of them use more memory if they have more. `memory_playing` is what they take with 2048 MB, `smallest_limit` what they need.
- The JVM gets faster while it runs, as it compiles what is used a lot. A scene takes eight minutes, a server runs for days. The runs for limits are
  shorter than that, for all of them.
- With the check of Xbox logins switched off, Geyser asks for the public keys at the first login and not before it takes players. So its `ready` is
  a bit too good, and `first_player` has the time of this request to the internet in it, as it would have in either case. Geyserite asks in the background.
- Geyser also runs as a plugin inside of a Java server, where it needs no process of its own. That isn't measured.
