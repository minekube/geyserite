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
| Runs on | All with Java | Linux, Windows | Linux, macOS |
| Extensions (`.jar`) | Yes | No | [No](docs/extensions.md) |
| Plugin for Paper, Velocity, Fabric | Yes | No | No |
| New versions of Geyser | At once | Compiled again | [Ported](#the-same-as-geyser-how-we-check) |

**Geyser and geyserlite are the older, proven ones.** Whoever plays on them runs the code that GeyserMC and its community have corrected for years.
Geyserite is a port of it, and finding out where it differs is much of our work. If you are not sure, take Geyser. If you want its code without a JVM, take
geyserlite. In its release 0.7.15, forms arrive without their buttons, and its heap of 256 MiB is too small for 20 players in our test, so start it with a larger one:
`-Xmx0 -XX:MaximumHeapSizePercent=50`. If you like to try something new, take Geyserite, on a test server first.

## In numbers

<!-- numbers:start - written by docs/readme/build.ts -->
The three are being measured. There are no numbers here until that is done, and none of the older ones.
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

There is no release yet, so build it with [Rust](https://rustup.rs). That works on Linux and macOS, with a C compiler and make
(`apt install build-essential` or `xcode-select --install`). On Windows, use the container.

```bash
git clone https://github.com/minekube/geyserite && cd geyserite
cargo build --release
./target/release/geyserite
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
