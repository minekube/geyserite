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

**Let phones, consoles and Windows PCs join your Java server.** Geyserite stands between Minecraft: Bedrock Edition and your Java Edition
server and translates, so everybody plays in the same world. It is GeyserMC's [Geyser](https://github.com/GeyserMC/Geyser), ported to
Rust: the same config and the same game, in one small program that needs no Java.

<p align="center">
  <a href="https://connect.minekube.com/geyserite/">Website</a> · <a href="https://connect.minekube.com/geyserite/overview">Docs</a> · <a href="#quick-start">Quick start</a> · <a href="#what-works">What works</a> · <a href="benchmarks/RESULTS.md">Benchmarks</a> · <a href="https://connect.minekube.com/changelog/?product=geyserite">Changelog</a> · <a href="https://minekube.com/discord">Discord</a>
</p>

<p align="center">
  <a href="https://github.com/minekube/geyserite/releases/latest/download/geyserite-paper.jar"><img src="docs/images/get-paper.svg" alt="Download the plugin for Paper and Folia" width="142"></a>
  <a href="https://github.com/minekube/geyserite/releases/latest/download/geyserite-velocity.jar"><img src="docs/images/get-velocity.svg" alt="Download the plugin for Velocity" width="142"></a>
  <a href="https://github.com/minekube/geyserite/releases/latest/download/geyserite-fabric.jar"><img src="docs/images/get-fabric.svg" alt="Download the mod for Fabric" width="142"></a>
  <a href="https://gate.minekube.com/guide/bedrock"><img src="docs/images/get-gate.svg" alt="Turn it on in Gate, it is built in" width="142"></a>
  <br>
  <a href="https://github.com/minekube/geyserite/releases/latest/download/geyserite-linux-amd64"><img src="docs/images/get-linux-amd64.svg" alt="Download the program for Linux on amd64" width="142"></a>
  <a href="https://github.com/minekube/geyserite/releases/latest/download/geyserite-linux-arm64"><img src="docs/images/get-linux-arm64.svg" alt="Download the program for Linux on arm64" width="142"></a>
  <a href="https://github.com/minekube/geyserite/releases/latest/download/geyserite-windows-amd64.exe"><img src="docs/images/get-windows.svg" alt="Download the program for Windows" width="142"></a>
  <a href="https://github.com/minekube/geyserite/releases/latest/download/geyserite-darwin-arm64"><img src="docs/images/get-macos.svg" alt="Download the program for macOS on Apple processors" width="142"></a>
</p>

<p align="center">
  Alpine: <a href="https://github.com/minekube/geyserite/releases/latest/download/geyserite-linux-amd64-musl">amd64</a>, <a href="https://github.com/minekube/geyserite/releases/latest/download/geyserite-linux-arm64-musl">arm64</a> · <a href="https://github.com/minekube/geyserite/pkgs/container/geyserite">Container</a> · <a href="https://github.com/minekube/geyserite/releases/latest">All files of the latest release</a> · <a href="https://github.com/minekube/geyserite/releases/latest/download/SHA256SUMS">Checksums</a>
</p>

https://github.com/user-attachments/assets/21112180-5a61-4a42-8406-830671fca9fc

## Why Geyserite

Letting Bedrock players in shouldn't cost you a bigger server. That is what Geyserite is for.

- **It is small**, and [a lot of work](#how-it-got-this-small) went into that. It fits beside the server you already have, or on a very small machine of its own.
  There is no heap size to choose.
- **It is one file.** Start it on Linux, macOS or Windows, and it is ready in about a second. Or let a [plugin](docs/plugins.md) for Paper, Velocity
  or Fabric do that, or [Gate](https://gate.minekube.com/guide/bedrock), which has it built in.
- **It is still Geyser.** The rules for the translation come from GeyserMC's source code, not from guesses. Your `config.yml`, Floodgate key, resource
  packs and mapping files work as they are.
- **It is proven against the original.** Simulated players do the same things through Geyser and through Geyserite, and every packet they get is compared,
  [field by field](docs/how-it-works.md#the-same-as-geyser-how-we-check). Hundreds of thousands of answers of Geyser's own classes and more than 3,500
  tests come on top.
- **It tells you what is going on.** Metrics, a trace of every login that shows where it failed, a health check and profiling are [built in](docs/telemetry.md).

<!-- numbers:start - written by docs/readme/build.ts -->
## 100 players in 40 MB

A container with 40 MB of memory is enough for 100 players in our benchmark. Geyser needs 1,536 MB for them, with the best flags we found.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/smallest-dark.svg">
    <img src="docs/images/smallest-light.svg" alt="The smallest container for 100 players, see the table below" width="640">
  </picture>
</p>

|  | Geyserite | geyserlite | Geyser |
| --- | ---: | ---: | ---: |
| **Smallest container for 20 players** | **32&nbsp;MB** | **896&nbsp;MB** | **768&nbsp;MB** |
| **Smallest container for 100 players** | **40&nbsp;MB** | **not&nbsp;with&nbsp;2,048&nbsp;MB** | **1,536&nbsp;MB** |
| Memory, 100 players | 81&nbsp;MB | lost&nbsp;players | 1,696&nbsp;MB |
| Processor time per player and second, 100 players | 15&nbsp;ms | lost&nbsp;players | 36&nbsp;ms |
| Round trip through the proxy, 100 players | 20&nbsp;ms | lost&nbsp;players | 17&nbsp;ms |
| The slowest 1 % of them, 100 players | 36&nbsp;ms | lost&nbsp;players | 213&nbsp;ms |
| From a restart until somebody plays | 993&nbsp;ms | 5.2&nbsp;s | 4&nbsp;s |
| Size of the program | 36&nbsp;MB | 182&nbsp;MB | 64&nbsp;MB |

Less is better. Simulated players walk around with 40 mobs near each of them. Each proxy has 4 processors and, except in the first two rows, 2,048 MB. geyserlite and Geyser run with a tuned heap here, as they need the smallest container with it. The size of Geyser is without the Java that it needs. Measured on 2026-12-28 on one rented server, and a real server with real players will differ.

**[All results](benchmarks/RESULTS.md)** also have the default commands, more load, and what players can and can't do with each of the three. **Measure it yourself** with `benchmarks/compare.sh --quick`, or without `--quick` for the whole of it. [How it works](benchmarks/README.md)
<!-- numbers:end -->

## How it got this small

Rust alone didn't do it. An early version of ours needed 1,152 MB for 50 players and couldn't keep up with them (in a harder test than the one above).
So we looked at what every megabyte is for, and at every copy of something that is already there:

| What we changed | Before | Now |
| --- | ---: | ---: |
| **Chunks are packed** with a coder we wrote for Minecraft's blocks. It beats zstd, which needs 4.1&nbsp;KB for the same chunk. | 19&nbsp;KB a chunk | **2.4&nbsp;KB** |
| **What is equal is there once.** Players at the same place see the same chunks, recipes, tags and skins, so they share them until somebody changes something. | 15&nbsp;MB a player, with 10 together | **2&nbsp;MB** |
| **Mappings are tables in the program**, not objects that are built at every start. | 15&nbsp;MB | **1&nbsp;MB** |
| **What players leave behind goes back to the system.** | 85&nbsp;MB when 100 have left | **34&nbsp;MB** |

- **Chunks that nobody reads don't stay in memory.** If a container gets short of it, they go to a file until somebody needs them.
- **The same packet is compressed once**, also if a whole crowd gets it.
- **A slow player costs the others nothing.** Queues only have room for what waits, and there is one limit for all of them.

Each number is from the time of that change, so they don't add up to the table above: today, 100 players and the program together take 81&nbsp;MB.
[What we tried](.agents/skills/geyser-performance/references/tried.md) also lists the ideas that failed, with the reason. To look inside a running
Geyserite, there is a [profiler](docs/profiling.md) in it.

## Quick start

**As a plugin:** put the jar for [Paper](https://github.com/minekube/geyserite/releases/latest/download/geyserite-paper.jar), [Velocity](https://github.com/minekube/geyserite/releases/latest/download/geyserite-velocity.jar) or [Fabric](https://github.com/minekube/geyserite/releases/latest/download/geyserite-fabric.jar)
into `plugins` or `mods`, start the server, and open port 19132 for TCP and UDP. That is all, also with Floodgate. [More about the plugins](docs/plugins.md)

**In [Gate](https://gate.minekube.com/guide/bedrock):** it is built in. Set `bedrock: true` in the config of Gate, which then downloads Geyserite and starts it.

**On its own:** download the program for [Linux](https://github.com/minekube/geyserite/releases/latest/download/geyserite-linux-amd64), [Windows](https://github.com/minekube/geyserite/releases/latest/download/geyserite-windows-amd64.exe) or [macOS](https://github.com/minekube/geyserite/releases/latest/download/geyserite-darwin-arm64), or [another file](https://github.com/minekube/geyserite/releases/latest), and start it in a
folder of its own:

```bash
# Or geyserite-linux-arm64, geyserite-darwin-arm64. On Alpine, geyserite-linux-amd64-musl or -arm64-musl.
# On Windows, geyserite-windows-amd64.exe
curl -fLo geyserite https://github.com/minekube/geyserite/releases/latest/download/geyserite-linux-amd64
chmod +x geyserite
./geyserite
```

Or as a container:

```bash
docker run -d --name geyserite -p 19132:19132/tcp -p 19132:19132/udp -v geyserite:/data \
  -e GEYSER_JAVA_ADDRESS=java.example.com \
  -e GEYSER_BEDROCK_SIGNALING_ADVERTISE_ADDRESSES=203.0.113.7 ghcr.io/minekube/geyserite
```

1. The first start writes a `config.yml`. Set `java.address` in it to your Java server.
2. Open port 19132 for **TCP and UDP**.
3. Add the server in Bedrock by its address, and play. Consoles need [a little help](https://geysermc.org/wiki/geyser/using-geyser-with-consoles/) with that, as with Geyser.

**Coming from the plugin of Geyser?** Swap the jars, Geyserite [takes over the config](docs/plugins.md#coming-from-the-plugin-of-geyser).
**From Geyser Standalone?** Make a copy of its folder and start Geyserite in it. It takes over your config, the `key.pem` of Floodgate, `packs`,
`custom_mappings` and saved logins. If you go back to Geyser later, whoever joined with Geyserite has to log in once more.

Routers, older clients, Kubernetes, memory limits and known problems are in [Running Geyserite](docs/running.md). To build it yourself, see
[Building](docs/building.md).

## What works

**Java 26.4.1, and Bedrock 26.40 to 26.71.** For other Java versions, put [ViaVersion](https://github.com/ViaVersion/ViaVersion) or ViaBackwards on the
server. Bedrock clients older than 26.60 need [`transport: both`](docs/running.md#how-players-connect).

| Area | What players and owners get |
| --- | --- |
| **Joining** | Microsoft accounts, offline servers and [Floodgate](https://geysermc.org/wiki/floodgate/), transfers between servers, resource packs |
| **World** | Chunks in all dimensions, block entities, skulls, maps, biomes, weather, the world border |
| **Playing** | Building, fighting, inventories, crafting, trading, enchanting, pistons, vehicles and riding |
| **Entities** | Mobs, players with their skins, armor stands, item frames, text displays |
| **Interface** | Chat, commands, scoreboards, boss bars, titles, books, dialogs as forms, statistics, advancements |
| **Custom content** | Items, blocks, skulls and biomes with the mapping files of Geyser, and resource packs |
| **Running it** | The `config.yml` of Geyser, [extras](docs/extras.md) for the off hand, a menu, capes, tall worlds and no jitter far away, console commands, health check, [profiling](docs/profiling.md), [telemetry](docs/telemetry.md) |

**What doesn't:**

- **Extensions for Geyser don't run**, as those `.jar` files need Java. [What works instead](docs/extensions.md)
- **Plugins that use the Java API of Geyser** don't find it. Those that use Floodgate work.
- Custom biomes have a [known problem](docs/running.md#known-problems) with Bedrock 26.45.

## Geyser, geyserlite or Geyserite?

| | [Geyser](https://github.com/GeyserMC/Geyser) | [geyserlite](https://github.com/minekube/geyserlite) | Geyserite |
| --- | --- | --- | --- |
| **Take it if** | you need extensions | you want its code without Java | you want the same game with a fraction of the memory |
| What it is | The original in Java, by GeyserMC | Geyser compiled to one program, by us | Geyser ported to Rust, by us |
| Released | Since 2019 | Since May 2026 | Since December 2026 |
| Needs Java | 21 or newer | No | No |
| Runs on | Everything with Java | Linux, Windows | Linux, macOS, Windows |
| Extensions (`.jar`) | Yes | No | [No](docs/extensions.md) |
| Plugin for Paper, Velocity, Fabric | Yes | No | [Yes](docs/plugins.md) |
| New versions of Geyser | At once | Compiled again | [Ported](docs/how-it-works.md#staying-up-to-date) |

## Join in

The most useful thing you can do is to play on it and [tell us what is off](CONTRIBUTING.md#something-is-wrong). If you want to change the code,
[CONTRIBUTING.md](CONTRIBUTING.md) says how, and [How it works](docs/how-it-works.md) shows you around. Whoever knows Geyser finds their way:
`JavaLevelChunkWithLightTranslator.java` is `level_chunk_with_light.rs`. Vulnerabilities go through [SECURITY.md](SECURITY.md).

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
