# Benchmarks: Geyser and Geyserite

The original Geyser Standalone (Java) and Geyserite (Rust) do the same work in the same container, and everything is
measured from outside. One command runs all of it:

```bash
cd benchmarks && bun install
bun run.ts                       # builds everything from this checkout, then several hours on a quiet machine
bun run.ts scene --rounds 1      # one part: scene, start or limits
bun run.ts --geyserite <image or Linux binary> --commit <hash>     # other sources of Geyserite
bun show.ts                      # the newest results as a table
```

It needs Docker with cgroup v2, 12 processors (the proxy gets 2, the players 4) and 16 GB. `bun run.ts --help` has the other options.
Two runs at the same time spoil each other, so the second one doesn't start. If other measurements use the same Docker, `--not-with` waits for
their containers, and `--stops-for` also stops a run in which one appears, keeps nothing of it and repeats it. `--yields-to`
does the same for a file that somebody who waits touches every few seconds. Everything it creates in Docker has the prefix
`geybench-` and is removed at the end, except for the images.

## What is compared

| `system` | What it is |
|---|---|
| `geyserite` | The image as it is released, with its health check, which counts too |
| `java` | Geyser 2.13.0-b1354 as it is downloaded, started with [the documented command](https://geysermc.org/wiki/geyser/creating-a-startup-script): `java -Xms1024M -jar Geyser-Standalone.jar` |
| `java-tuned` | The same jar with the flags that were best for it in our tries: SerialGC, compact object headers and an AOT cache from an earlier run, which makes the start faster. No fixed heap, so that the JVM decides by the limit |

Both speak to the same Java version of Minecraft and the newest Bedrock version that both know. Java runs on Eclipse Temurin 25,
the current version with long-term support. `systems` in the results has versions, commits, images and complete commands.
Both read the same `config.yml`. Three settings in it are not the defaults, for both proxies: no Xbox login and no rate limit, as the
players are simulated and share an address, and `forward-player-ping`, as the round trip would end at the proxy without it.

## What happens

- **The players** are the test clients of `crates/geyserite-test-harness`. They log in encrypted and compressed over RakNet or NetherNet, with
  skins as the game makes them, load 289 chunks and walk back and forth, so chunks come and go. They join one after the other.
- **The chunks** are real: `world.ts` lets the server of Mojang generate 1296 of them once, always with the same seed (with that you accept the
  [EULA of Minecraft](https://aka.ms/MinecraftEULA)). More places are needed than that, so they come again turned and mirrored.
- **The Java servers** are simulated by the same program, so that both proxies get the same packets: five players
  in each world, 40 mobs around each, blocks, scoreboards and a player list of 90 others. Each mob moves in every tick. A real server sends that
  at most in every third one, so this is the traffic of 120 mobs that all move.
- **The containers** have the same limits: 2 processors and 2048 MB without swap, if nothing else is said. Before the first
  run each proxy runs once, so that it has its downloads. They have internet as usual: Geyser gets the public keys for logins
  from Microsoft at its start and lets nobody in without them. Only the server for skins is cut off, as the skins are invented.
- **10, 50 and 100 players** are scenes of their own, each with a new container. If a proxy loses a player, the whole scene is not in the numbers.
  `runs` still has it, with the reason.
- **The page cache:** before each scene, the files of the image and of the folder are taken out of the memory of the machine. Otherwise what an
  earlier container has read would be missing in the numbers and in the limits, for Geyserite up to 28 MB.
- **The warm-up:** everybody walks twice as long, and only the second half counts, as a JVM compiles most of its code when the first players
  come. Only `join_median` has these joins in it.
- **The order** changes with every round. There are at least three, and all results have the median, the lowest and the highest.

## What the numbers mean

MB are 1,000,000 bytes everywhere, also in the limits.

| `metric` | Meaning |
|---|---|
| `memory_idle`, `memory_playing`, `memory_left` | Memory of the container as `docker stats` shows it, without the files that the kernel can drop. Median of the seconds in which everybody walks, and of the last 5 of 30 seconds before the first player came and after all left |
| `smallest_limit` | The smallest container that is enough in every round, see below |
| `cpu_per_player_second` | Processor time of the container while everybody walks, for one player in one second |
| `cpu_scene` | Processor time from the start of the container until everybody has left again |
| `round_trip_median`, `round_trip_p99` | From the Java server through the proxy to the client and back again: a keep-alive packet, twice a second for each player. It goes through the proxy twice, and the simulated client is in it as well |
| `join_median` | From the first packet of a client until it stands in the world. It includes the work of the client |
| `ready`, `first_player` | From the start of the container until the proxy answers to a ping, and until the first player stands in the world. `first` starts with an empty folder and internet, `later` has the downloads of an earlier run and its files in memory, as after a restart |
| `program`, `image`, `image_download` | The binary or the jar, the files of the whole image, and these with gzip |

**When a limit is enough.** That nothing crashes is not a proof: with too little memory Linux drops pages of the program and reads them from
the disk again and again, and a JVM collects garbage all the time. Both still run, but hardly answer. So all of this has to be true:

1. All players join one after the other, get their chunks, walk for 20 seconds and stay.
2. In these seconds not more than 250 pages of files (1 MB) per second are read again (`workingset_refault_file`).
3. The median of the round trips is at most twice the one with 2048 MB, plus 20 ms.
4. The system didn't end anything.

**The heap of Java decides much of its number.** A JVM takes the heap that it is allowed to have before it cleans up properly, so
`memory_playing` of `java` says more about `-Xms1024M` than about what Geyser needs. That is why there is `java-tuned`, and why the smallest limit
is the fairer number: it is tried with 35, 45 and 55 % of the limit for the heap, and the best of them counts. `java` has none, as
its heap alone is larger than these limits. Its other parts (classes, compiled code) hardly depend on flags.

**The memory of the kernel.** Sockets, page tables and stacks count for the limit of a container. The kernel of OrbStack
doesn't count them (`kernel_memory_is_counted`). There they are calculated in `images/watch.sh`, are in all memory numbers and
also stand alone as `kernel_mb`. The smallest limits are too good by about this amount there, for both proxies.

## The format of the results

`results/<date>-<machine>.json`, checked and explained in [results.ts](results.ts). For a table or a chart, `summary` is enough:

```json
{ "metric": "memory_playing", "unit": "MB", "system": "geyserite", "transport": "raknet", "players": 100, "median": 0, "min": 0, "max": 0, "runs": 3 }
```

`runs` has every single run with its time and the load of the machine, also those that failed. **Only publish numbers of a file with `"status": "final"`.**
A `trial` has too few runs or a busy machine.

## What this doesn't tell

- Two processors are little for a JVM with many players, as it needs them for compiling and for garbage as well. If it doesn't reach a step with
  them, that is a result for two processors only. `--cpus 4 --out results/<name>.json` measures the same with four, in a file of its own.
- The players are simulated. They walk, but don't fight, build, open chests or use forms, and nobody uses Floodgate.
- The servers are simulated too. A real server sends more kinds of packets, and its chunks repeat less.
- Everything runs on one machine, so there is no real network with its delay and losses.
- Geyserite and its test clients come from the same authors and share their code for the packets of Bedrock.
- Both proxies use more memory if they have more. `memory_playing` is what they take with 2048 MB, `smallest_limit` what they need.
- The JVM gets faster while it runs, as it compiles what is used a lot. A scene takes a few minutes, a server runs for days.
- With the check of Xbox logins switched off, Geyser asks for the public keys at the first login and not before it takes players. So its `ready` is
  a bit too good, and `first_player` has the time of this request to the internet in it, as it would have in either case. Geyserite asks in the background.
- Geyser also runs as a plugin inside of a Java server, where it needs no process of its own. That isn't measured.
