<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/header-dark.svg">
    <img src="docs/images/header-light.svg" alt="Geyserite: Bedrock players on Java servers. GeyserMC's Geyser, ported to Rust." width="960">
  </picture>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Java-26.4.1-d9691e?style=flat-square" alt="Java 26.4.1">
  <img src="https://img.shields.io/badge/Bedrock-26.40_to_26.71-009e8c?style=flat-square" alt="Bedrock 26.40 to 26.71">
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT,_login_LGPL--3.0-59636e?style=flat-square" alt="MIT license, the Microsoft login LGPL 3.0 or later"></a>
</p>

Geyserite lets players of Minecraft: Bedrock Edition, on phones, consoles and Windows, join Java Edition servers. It is a port of
[Geyser](https://github.com/GeyserMC/Geyser) Standalone to Rust. It takes the same configuration, is meant to behave the same, and
is one program that needs no Java.

<p align="center">
  <a href="#three-ways-to-run-geyser">Comparison</a> · <a href="#quick-start">Quick start</a> · <a href="#what-works">What works</a> · <a href="#how-it-works">How it works</a> · <a href="#the-same-as-geyser-how-we-check">How we check it</a> · <a href="docs/README.md">Docs</a>
</p>

## Three ways to run Geyser

- **[Geyser](https://github.com/GeyserMC/Geyser)** is the original, in Java, by GeyserMC. It exists since 2019, and many servers use it.
- **[geyserlite](https://github.com/minekube/geyserlite)** is Geyser itself with a few small patches, compiled to one program with GraalVM Native Image. It is ours as
  well, and has had releases since May 2026.
- **Geyserite** is Geyser written again in Rust. It has no release yet.

| | Geyser | geyserlite | Geyserite |
| --- | --- | --- | --- |
| Runs the code of GeyserMC | Yes | Yes | No, a port |
| Needs Java | 21 or newer | No | No |
| Garbage collector | Yes | Yes | No |
| Runs on | All with Java | Linux, Windows | Linux, macOS, Windows |
| Extensions (`.jar`) | Yes | No | [No](docs/extensions.md) |
| Plugin for Paper, Velocity, Fabric | Yes | No | No |
| New versions of Geyser | At once | Compiled again | [Ported](#the-same-as-geyser-how-we-check) |

**Geyser and geyserlite are the older, proven ones.** Whoever plays on them runs the code that GeyserMC and its community have corrected for years.
Geyserite is a port of it, and finding out where it differs is much of our work. If you are not sure, take Geyser. If you want its code without a JVM, take
geyserlite. In its release 0.7.15, forms arrive without their buttons, and its heap of 256 MiB is too small for 20 players in our test, so start it with a larger one:
`-Xmx0 -XX:MaximumHeapSizePercent=50`. If you like to try something new, take Geyserite, on a test server first.

## In numbers

<!-- numbers:start - written by docs/readme/build.ts -->
| Smallest container for | Geyserite | geyserlite | geyserlite, tuned | Geyser | Geyser, tuned |
| --- | ---: | ---: | ---: | ---: | ---: |
| 20 players | **32&nbsp;MB** | not with 2,048&nbsp;MB | **896&nbsp;MB** | **1,280&nbsp;MB** | **768&nbsp;MB** |
| 100 players | **40&nbsp;MB** | not with 2,048&nbsp;MB | not with 2,048&nbsp;MB | **2,048&nbsp;MB** | **1,536&nbsp;MB** |

Simulated players with 40 mobs around each of them, over RakNet, with 4 processors
of this machine: Hetzner CCX43, 16 dedicated vCPUs (AMD EPYC-Milan), a shared host. Measured on 2026-12-28. A container is large enough if everybody stays while they walk for 45 seconds, and a round trip takes at most twice as long as with 2,048 MB, plus 20 ms. The documented command of Geyser asks for a heap of 1024 MiB (`-Xms1024M`), and its limit is mostly that. The tuned one shows what Geyser needs. geyserlite as it is released has a heap of at most 256 MiB, whatever its container has, and the tuned one takes a share of the memory. Its newest release speaks an older version of Java, so ViaProxy translates for it. What ViaProxy needs is not in its numbers, only the time is. [All results](benchmarks/results/2026-12-28-linux-x86_64.json)

With 20 players, geyserlite kept all of them in 0 of 3 runs. With 100 players, geyserlite kept all of them in 0 of 3 runs. With 100 players, geyserlite, tuned kept all of them in 0 of 3 runs. With 100 players, Geyser had to wait for a processor in up to 54 % of the time, so its round trips are partly waiting. With 100 players, Geyser, tuned had to wait for a processor in up to 54 % of the time, so its round trips are partly waiting.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/numbers-dark.svg">
    <img src="docs/images/numbers-light.svg" alt="The proxies in numbers, see the table below" width="640">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/memory-dark.svg">
    <img src="docs/images/memory-light.svg" alt="Memory of the proxies with up to 100 players, see the table below" width="640">
  </picture>
</p>

Less is better everywhere. Unless it says something else, each may use 2,048 MB. Java takes the heap that it is allowed to have, so the smallest container says more about what is needed. A round trip goes twice through the proxy, without a network and with `forward-player-ping`, which is off by default.

<details>
<summary>The numbers as a table, and how they were measured</summary>

|  | Geyserite | geyserlite | geyserlite, tuned | Geyser | Geyser, tuned |
| --- | ---: | ---: | ---: | ---: | ---: |
| Smallest container for 20 players | 32 MB | 2,048 MB are not enough | 896 MB with `-XX:MaximumHeapSizePercent=35` | 1,280 MB | 768 MB with `-XX:MaxRAMPercentage=35` |
| Smallest container for 100 players | 40 MB | 2,048 MB are not enough | 2,048 MB are not enough | 2,048 MB | 1,536 MB with `-XX:MaxRAMPercentage=65` |
| Memory before anybody plays | 38 MB (38 to 39 MB) | not measured | 384 MB (357 to 399 MB) | 1,016 MB (1,011 to 1,031 MB) | 663 MB (663 to 686 MB) |
| Memory with 20 players | 53 MB | lost players | 789 MB (783 to 963 MB) | 1,592 MB (1,560 to 1,599 MB) | 1,128 MB (1,108 to 1,178 MB) |
| Memory with 100 players | 81 MB (81 to 82 MB) | lost players | lost players | 1,641 MB (1,631 to 1,661 MB) | 1,696 MB (1,689 to 1,699 MB) |
| Processor time per player and second, 20 players | 21 ms (21 to 22 ms) | lost players | 67 ms (66 to 68 ms) | 42 ms (41 to 45 ms) | 43 ms (42 to 45 ms) |
| Processor time per player and second, 100 players | 15 ms | lost players | lost players | 36 ms | 36 ms (36 to 37 ms) |
| Round trip through the proxy, 20 players | 18 ms (17 to 18 ms) | lost players | 14 ms (13 to 14 ms) | 13 ms (13 to 14 ms) | 13 ms (13 to 15 ms) |
| Round trip through the proxy, 100 players | 20 ms (19 to 20 ms) | lost players | lost players | 17 ms (16 to 19 ms) | 17 ms (16 to 18 ms) |
| The slowest 1 % of the round trips, 20 players | 24 ms (24 to 29 ms) | lost players | 57 ms (57 to 228 ms) | 35 ms (35 to 47 ms) | 42 ms (36 to 43 ms) |
| The slowest 1 % of the round trips, 100 players | 36 ms (30 to 36 ms) | lost players | lost players | 213 ms (199 to 281 ms) | 213 ms (200 to 213 ms) |
| From a restart until it answers a ping | 305 ms (251 to 319 ms) | 4.1 s (4 to 4.3 s) | 4 s (4 to 4.2 s) | 4.5 s (4.4 to 4.5 s) | 3 s (2.9 to 3 s) |
| From a restart until the first player is in the world | 993 ms (889 ms to 1 s) | 5.1 s (5 to 5.7 s) | 5.2 s (5.1 to 5.3 s) | 5.8 s (5.5 to 5.8 s) | 4 s (3.8 to 4 s) |
| Size of the program, without a JRE | 36 MB | 182 MB | 182 MB | 64 MB | 64 MB |

The median of at least three runs, with the lowest and the highest. Memory, processor time and round trips are
from 30 seconds in which everybody walks around. The first players had walked for 5.3 minutes before, as Java gets faster while it runs. The machine has 16 cores, 61 GB and linux 6.8.0-155-generic. The start is one with the files of an earlier run.

- Geyserite: geyserite 0.1.0, `geyserite`
- geyserlite: 0.7.15, Geyser 2.12.2-b1351 (58c6313e8), `/geyserlite --nogui -DGeyser.RakRateLimitingDisabled=true`
- geyserlite, tuned: 0.7.15, Geyser 2.12.2-b1351 (58c6313e8), `/geyserlite --nogui -Xmx0 -XX:MaximumHeapSizePercent=50 -DGeyser.RakRateLimitingDisabled=true`
- Geyser: 2.13.0-b1358, jdk-25.0.5.1+2, `java -Xms1024M -DGeyser.RakRateLimitingDisabled=true -jar /opt/geyser.jar --nogui`
- Geyser, tuned: 2.13.0-b1358, jdk-25.0.5.1+2, `java -XX:+UseG1GC -XX:+UseCompactObjectHeaders -XX:MaxRAMPercentage=50 -XX:AOTCache=/opt/geyser.aot -DGeyser.RakRateLimitingDisabled=true -jar /opt/geyser.jar --nogui`
- geyserlite lost players in 6 of 6 runs, which are not in the numbers. `problem` in `runs` says what happened.
- geyserlite, tuned lost players in 3 of 6 runs, which are not in the numbers. `problem` in `runs` says what happened.
- The Java images are our own: Geyser is only a jar, and they have it on eclipse-temurin:25-jre. Compare `program`, not the images.
- With the documented command, Geyser has a heap of 1024 MiB whatever the limit is (-Xms1024M). So its smallest limit says more about this flag than about what Geyser needs, which `java-tuned` shows.
- geyserlite is Geyser 2.12.2-b1351, which only speaks Java 26.3, and the servers here speak 26.4.1. So ViaProxy 3.5.1 translates between them, in a container of its own. Its memory and processor time don't count for geyserlite, but its time is in the round trips, the joins and the first player.
- As released, geyserlite has at most 256 MiB for its heap, whatever the limit is. `geyserlite-tuned` has a share of the limit instead.
- The search for the smallest limits started with those of 2026-12-28-linux-x86_64-limits.json, which was a search over all sizes of the heap. Here only the best size of it was tried and those next to it.

**With more load, 3 runs:** The same as above, but every mob moves in each tick, about three times as often as on a real server. Geyser was only measured with the tuned command here. [All results](benchmarks/results/2026-12-28-linux-x86_64-heavy.json)

Simulated players with 40 mobs around each of them, over RakNet, with 4 processors
of this machine: Hetzner CCX43, 16 dedicated vCPUs (AMD EPYC-Milan), a shared host. Measured on 2026-12-28. geyserlite as it is released has a heap of at most 256 MiB, whatever its container has, and the tuned one takes a share of the memory. Its newest release speaks an older version of Java, so ViaProxy translates for it. What ViaProxy needs is not in its numbers, only the time is.

With 100 players, geyserlite kept all of them in 0 of 3 runs. With 100 players, geyserlite, tuned kept all of them in 0 of 3 runs. With 100 players, Geyser, tuned had to wait for a processor in up to 84 % of the time, so its round trips are partly waiting.

|  | Geyserite | geyserlite | geyserlite, tuned | Geyser, tuned |
| --- | ---: | ---: | ---: | ---: |
| Memory before anybody plays | 38 MB (38 to 39 MB) | not measured | not measured | 684 MB (652 to 700 MB) |
| Memory with 100 players | 82 MB (81 to 83 MB) | lost players | lost players | 1,666 MB (1,648 to 1,671 MB) |
| Processor time per player and second, 100 players | 16 ms (15 to 16 ms) | lost players | lost players | 38 ms (38 to 39 ms) |
| Round trip through the proxy, 100 players | 13 ms (12 to 20 ms) | lost players | lost players | 698 ms (606 to 705 ms) |
| The slowest 1 % of the round trips, 100 players | 39 ms (35 to 47 ms) | lost players | lost players | 5.9 s (5.7 to 6.7 s) |

All runs, the commands and what they don't tell are in [`benchmarks`](benchmarks/README.md).

</details>

**What players can do:** the [scenes](e2e/README.md#whole-sessions-on-a-real-server) in which simulated players join a real Paper server, build, trade, ride and die. They were written for Geyserite, so that it passes says only that it does what we test. For every failure of the others we read their source, and it only counts if players can notice it. 2026-12-28, [all results](benchmarks/results/2026-12-28-linux-x86_64-scenes.json)

|  | Geyserite | geyserlite | Geyser |
| --- | ---: | ---: | ---: |
| Player scenes passed | 116 of 116 | 95 of 105 | 108 of 112 |
| Not counted, see below | 0 | 11 | 4 |

<details>
<summary>What geyserlite did not pass</summary>

- `configuration::code_of_conduct`, `talk::dialogs`, `forms::statistics`, `forms::advancements`, `forms::settings`, `forms::gamerules`, `forms::floodgate`: Forms arrive without their buttons, texts and inputs, as the program lacks what Java needs to read and write them (reflection of GraalVM).
- `blocks::block_entities`: The window of a jigsaw block shows no pool, whatever it is on the server.
- `texts::book`: When a player fills a page of a book to its limit of 256 characters and signs it, the last two are not shown anymore.
- `entities::first_painting`: The painting Alban is missing. It is the default of Java, so Paper doesn't name it, and Geyser waits for the name.

Not counted, as the scene or the version of Java is the reason, and not geyserlite:

- `versions::play_with_each`: It does not know the bricks of snow of Java 26.4, and ViaProxy shows another block instead.
- `blocks::every_block`, `blocks::every_block_alone`: The new blocks of Java 26.4 look like older ones that ViaProxy chose.
- `catalog::every_item`: The server corrects new items of Java 26.4 after a move, as ViaProxy made older ones of them.
- `catalog::creative_menu`: The creative menu shows the new items of Java 26.4, but nobody can take them, as this version does not know them.
- `texts::long_pages`: Of a page with 300 characters the client gets 254, where the scene wants the 256 that fit. Nobody can read the rest either way.
- `items::lodestone_compass`: The scene asks where a compass without a lodestone points to, and gets no answer. Nobody has checked if the real game ever asks that.
- `adventures::end_portal`: blocks::every_block had left its blocks where this scene lets the player come home. Without them, it passes.
- `looks::every_entity`: The new mobs and projectiles of Java 26.4 look like older ones that ViaProxy chose.
- `events::every_event`: ViaProxy translates the explosion of a creeper in Java 26.4 with a few more effects.
- `items::craft_without_a_table`: The scene puts four items into the crafting grid with one request, and the answer lacks the last. Nobody has checked if the real game ever does it with one.

</details>

<details>
<summary>What Geyser did not pass</summary>

- `blocks::block_entities`: The window of a jigsaw block shows no pool, whatever it is on the server.
- `catalog::creative_menu`: Whoever takes a hopper minecart from the creative menu gets one with a furnace.
- `texts::book`: When a player fills a page of a book to its limit of 256 characters and signs it, the last two are not shown anymore.
- `entities::first_painting`: The painting Alban is missing. It is the default of Java, so Paper doesn't name it, and Geyser waits for the name.

Not counted, as the scene or the version of Java is the reason, and not Geyser:

- `texts::long_pages`: Of a page with 300 characters the client gets 254, where the scene wants the 256 that fit. Nobody can read the rest either way.
- `items::lodestone_compass`: The scene asks where a compass without a lodestone points to, and gets no answer. Nobody has checked if the real game ever asks that.
- `events::every_event`: It notes an error for explosions without a sound of their own, which a player does not notice.
- `items::craft_without_a_table`: The scene puts four items into the crafting grid with one request, and the answer lacks the last. Nobody has checked if the real game ever does it with one.

</details>
<!-- numbers:end -->

### Reproduce it yourself

```bash
git clone https://github.com/minekube/geyserite && cd geyserite
benchmarks/compare.sh --quick    # a first look, not good enough to publish
benchmarks/compare.sh            # builds, measures and plays everything
```

- **It needs** [Bun](https://bun.sh), Docker with cgroup v2, 12 processors, 16 GB of memory and internet. A smaller machine gives other numbers.
- **It takes** a bit more than 6 hours on the machine of these numbers, after the images are built. The same command goes on where it was if you stop it.
- **It does** the same with every proxy: simulated Bedrock players log in, load chunks of a real world and walk around, in containers with the same limits.
  The Java servers behind it are simulated as well, so that all proxies get the same packets.
- **It doesn't tell** how a real server with real players, a real network and fights behaves, or how a JVM does after days. The simulated
  players share their code for Bedrock packets with Geyserite, as they have the same authors.

[benchmarks/README.md](benchmarks/README.md) says exactly what is compared, with which flags, what each number means and what they don't tell. If you
get other results, please open an issue with your file.

## What works

| Area | What players and owners get |
| --- | --- |
| **Joining** | NetherNet and RakNet, Microsoft accounts, offline servers and [Floodgate](https://geysermc.org/wiki/floodgate/), transfers between servers, resource packs |
| **World** | Chunks in all dimensions, block entities, skulls, maps, biomes, weather, the world border |
| **Playing** | Building, fighting, inventories, crafting, trading, enchanting, pistons, vehicles and riding |
| **Entities** | Mobs, players with their skins, armor stands, item frames, text displays |
| **Interface** | Chat, commands, scoreboards, boss bars, titles, books, dialogs as forms, statistics, advancements |
| **Custom content** | Items, blocks, skulls and biomes with the mapping files of Geyser, and resource packs. Custom biomes have a [known problem](docs/running.md#known-problems) with Bedrock 26.45 |
| **Running it** | The `config.yml` of Geyser, console commands, health check, [profiling](docs/profiling.md) and [telemetry](docs/telemetry.md) |

**Versions:** Java 26.4.1, and Bedrock 26.40 to 26.71. For other Java versions put
[ViaVersion](https://github.com/ViaVersion/ViaVersion) or ViaBackwards on the server. Bedrock clients older than 26.60 need
[`transport: both`](docs/running.md#how-players-connect). Consoles can't add a server by its address without
[help](https://geysermc.org/wiki/geyser/using-geyser-with-consoles/), as with Geyser.
These are the versions of Geyser 2.13.0 at commit [d34130ba1](https://github.com/GeyserMC/Geyser/tree/d34130ba123c4a6e9a3b7bde2c8180faf1b56f7e).

**What is different:**

- **Extensions for Geyser don't run**, as those `.jar` files need Java. The log warns about each one.
  [What works instead](docs/extensions.md): mapping files, resource packs, plugins on the Java server, or an extension in Rust.
- There is only the standalone program, no plugin for Paper, Velocity or Fabric, and no window.
- It is new. Geyser has been played by many people for years, Geyserite has not.

## Quick start

There is no release yet, so build it with [Rust](https://rustup.rs). It needs a C compiler, and on Linux and macOS make: `apt install build-essential`,
`xcode-select --install`, or on Windows the "Desktop development with C++" of the
[Build Tools for Visual Studio](https://visualstudio.microsoft.com/downloads/), which Rust offers to install.

```bash
git clone https://github.com/minekube/geyserite && cd geyserite
cargo build --release
./target/release/geyserite     # On Windows: .\target\release\geyserite.exe
```

Or as a container:

```bash
docker build -t geyserite .
docker run -d --name geyserite -p 19132:19132/tcp -p 19132:19132/udp -v geyserite:/data \
  -e GEYSER_JAVA_ADDRESS=java.example.com \
  -e GEYSER_BEDROCK_SIGNALING_ADVERTISE_ADDRESSES=203.0.113.7 geyserite
```

The first start writes a `config.yml`. Set `java.address` to your server, open port 19132 for **TCP and UDP**, and add the server in
Bedrock by its address.

**Coming from Geyser Standalone?** Start Geyserite in the folder you have. It reads the `config.yml`, the `key.pem` of Floodgate, `packs` and
`custom_mappings`. Keep a copy of the folder, as an older config is updated.
Saved Microsoft logins (`saved-user-logins`) go on working. Only if you go back to Geyser, whoever joined with Geyserite has to log in once more. Your
[extensions](docs/extensions.md) don't run.

Networks behind a router, older clients, Kubernetes, memory limits and known problems: [docs/running.md](docs/running.md).
[All pages](docs/README.md).

## Watching it run

Geyserite can tell an [OpenTelemetry](https://opentelemetry.io) collector how it is doing. Geyser has nothing like this. It is off until you
say in the `config.yml` where the collector is:

```yaml
telemetry:
  endpoint: "http://127.0.0.1:4318"
```

It sends metrics such as players, traffic and memory, a trace that shows how long each step of a login took and where it failed, and one record
at the end of each session with what the player used. Nothing of it tells who a player is, unless you turn that on.
[docs/telemetry.md](docs/telemetry.md) lists all of it, and starts a collector with a dashboard to try it.

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/how-it-works-dark.svg">
    <img src="docs/images/how-it-works-light.svg" alt="Bedrock players connect over NetherNet or RakNet. Geyserite reads their packets, translates them and writes Java packets for the server, and the same in the other direction." width="560">
  </picture>
</p>

The two editions have different blocks, items, inventories and physics. Geyserite keeps what a player knows of the world, and translates
each packet into what the other side would have sent. The rules for it are the work of GeyserMC. The structure is theirs as well, so whoever knows
Geyser finds their way: `JavaLevelChunkWithLightTranslator.java` is `level_chunk_with_light.rs`.

## The same as Geyser? How we check

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/port-dark.svg">
    <img src="docs/images/port-light.svg" alt="Which Java files of Geyser have a counterpart in Rust, by area" width="640">
  </picture>
</p>

The files without a counterpart are for other platforms, or Rust does without them. The analyzer has the
[reason for each](tools/port-analyzer/src/config.ts). A counterpart only says that somebody ported the file, not that it is right. That is why
there are more ways to look at it:

| Check | What it does |
| --- | --- |
| [Port analyzer](tools/port-analyzer) | Which Java files have no counterpart, and unfinished places in the Rust code |
| Bytes from Java | Packets that CloudburstMC Protocol and MCProtocolLib wrote are read and written again, and have to be the same bytes. They are a part of more than 3,500 tests |
| Answers of Java | Classes of Geyser were asked hundreds of thousands of random [questions](tools/java-oracle), and the port has to give the same answers |
| [Side by side](e2e/README.md#the-same-as-the-java-geyser) | The same players do the same things through Geyser and Geyserite, on the same Paper server. Every packet they get is compared, field by field, except for a [short list](crates/geyserite-test-harness/tests/compare/known.rs) of what is random or has no order |
| [Live tests](e2e/README.md) | Players in Rust join a Paper server, build, open chests, ride and die. With every supported version they join, see each other, open a chest and build. A second set plays on a network of servers behind Velocity |
| [Attacks](e2e/README.md) | Floods, garbage and connections that vanish, while somebody else keeps playing |
| The real game | Bedrock 26.45 on Android, played on a Paper server by one player. Newer versions, consoles, iOS, Windows and several real players at once have not been tried yet |

**Staying up to date:** Geyser and its libraries are submodules in [`upstream`](upstream). For a new version, the difference between the old
and the new Java source is ported file by file, and the submodule only moves when all of it is there and tested. Code and submodules are
at Geyser d34130ba1 now, and [PORTING_NEXT_STEPS.md](PORTING_NEXT_STEPS.md) says what is open.

## Development

```bash
cargo test --workspace
cargo test -p geyserite-test-harness --test live   # needs Docker
```

| Crate | What it does |
| --- | --- |
| [`geyserite-core`](crates/geyserite-core) | Sessions, translators, registries, everything that knows the game |
| [`geyserite-api`](crates/geyserite-api) | For extensions |
| [`geyserite-standalone`](crates/geyserite-standalone) | The program and its console |
| [`geyserite-health`](crates/geyserite-health) | Tells a container whether it takes players |
| [`geyserite-protocol-java`](crates/geyserite-protocol-java) | The protocol of Java Edition, from MCProtocolLib |
| [`geyserite-minecraft-auth`](crates/geyserite-minecraft-auth) | The Microsoft login of Java Edition, from MinecraftAuth. Under the LGPL |
| [`bedrock-protocol-rs`](crates/bedrock-protocol-rs) | The protocol of Bedrock Edition, from CloudburstMC Protocol |
| [`rak-rs`](crates/rak-rs) | RakNet, from CloudburstMC Network |

[CONTRIBUTING.md](CONTRIBUTING.md) says how to report a bug or port something. Vulnerabilities go through [SECURITY.md](SECURITY.md).

## Thank you, GeyserMC

Nothing here would exist without the people behind [Geyser](https://github.com/GeyserMC/Geyser). They found out, over years and in the open, how two
games that were never meant to talk to each other can share a world. We translated their work into another language. If Geyserite is useful to you,
[support them](https://opencollective.com/geysermc).

Thanks as well to [CloudburstMC](https://github.com/CloudburstMC) for the Bedrock protocol and its network,
to everybody behind [MCProtocolLib](https://github.com/GeyserMC/MCProtocolLib), to RK_01 for
[MinecraftAuth](https://github.com/RaphiMC/MinecraftAuth), and to
[NetrexMC](https://github.com/NetrexMC/RakNet) and [bedrock-crustaceans](https://github.com/bedrock-crustaceans), whose Rust crates we started from.

## License

Geyserite is under the [MIT license](LICENSE), with two exceptions:

- **The Microsoft login** in [`crates/geyserite-minecraft-auth`](crates/geyserite-minecraft-auth) is a part of
  [MinecraftAuth](https://github.com/RaphiMC/MinecraftAuth) by RK_01/RaphiMC and contributors, translated to Rust. It stays under the
  [LGPL](crates/geyserite-minecraft-auth/LICENSE), version 3 or later. You may change it and
  [build Geyserite with it](docs/building.md#with-a-changed-geyserite-minecraft-auth).
- **What comes from CloudburstMC, NetrexMC and bedrock-crustaceans**, mostly the Bedrock protocol, RakNet and NBT, is under the
  [Apache License 2.0](crates/bedrock-protocol-rs/LICENSE).

[NOTICE](NOTICE) says who wrote what, and that a part of the data comes from Minecraft. If you pass the program on, pass its licenses on with it:
`geyserite-licenses.txt` in a release, `/usr/share/doc/geyserite/licenses.txt` in the image, or what [`tools/licenses.sh`](tools/licenses.sh) prints.

Geyserite is made by [Minekube](https://minekube.com). It is not affiliated with or endorsed by GeyserMC, Mojang or Microsoft, so please do
not ask them for help with it. Minecraft is a trademark of Mojang Synergies AB.
