# How Geyserite works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/how-it-works-dark.svg">
    <img src="images/how-it-works-light.svg" alt="Bedrock players connect over NetherNet or RakNet. Geyserite reads their packets, translates them and writes Java packets for the server, and the same in the other direction." width="560">
  </picture>
</p>

The two editions have different blocks, items, inventories and physics. Geyserite keeps what a player knows of the world, and translates
each packet into what the other side would have sent. The rules for it are the work of GeyserMC. The structure is theirs as well, so whoever knows
Geyser finds their way: `JavaLevelChunkWithLightTranslator.java` is `level_chunk_with_light.rs`.

## Where is what

| Crate | What it does |
| --- | --- |
| [`geyserite-core`](../crates/geyserite-core) | Sessions, translators, registries, everything that knows the game |
| [`geyserite-api`](../crates/geyserite-api) | For extensions |
| [`geyserite-standalone`](../crates/geyserite-standalone) | The program and its console |
| [`geyserite-windows`](../crates/geyserite-windows) | What asks Windows for something |
| [`geyserite-health`](../crates/geyserite-health) | Tells a container whether it takes players |
| [`geyserite-protocol-java`](../crates/geyserite-protocol-java) | The protocol of Java Edition, from MCProtocolLib |
| [`geyserite-minecraft-auth`](../crates/geyserite-minecraft-auth) | The Microsoft login of Java Edition, from MinecraftAuth. Under the LGPL |
| [`bedrock-protocol-rs`](../crates/bedrock-protocol-rs) | The protocol of Bedrock Edition, from CloudburstMC Protocol |
| [`rak-rs`](../crates/rak-rs) | RakNet, from CloudburstMC Network |

```bash
cargo test --workspace
cargo test -p geyserite-test-harness --test live   # needs Docker
```

## The same as Geyser? How we check

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/port-dark.svg">
    <img src="images/port-light.svg" alt="Which Java files of Geyser have a counterpart in Rust, by area" width="640">
  </picture>
</p>

The files without a counterpart are for other platforms, or Rust does without them. The analyzer has the
[reason for each](../tools/port-analyzer/src/config.ts). A counterpart only says that somebody ported the file, not that it is right. That is why
there are more ways to look at it:

| Check | What it does |
| --- | --- |
| [Port analyzer](../tools/port-analyzer) | Which Java files have no counterpart, and unfinished places in the Rust code |
| Bytes from Java | Packets that CloudburstMC Protocol and MCProtocolLib wrote are read and written again, and have to be the same bytes. They are a part of more than 3,500 tests |
| Answers of Java | Classes of Geyser were asked hundreds of thousands of random [questions](../tools/java-oracle), and the port has to give the same answers |
| [Side by side](../e2e/README.md#the-same-as-the-java-geyser) | The same players do the same things through Geyser and Geyserite, on the same Paper server. Every packet they get is compared, field by field, except for a [short list](../crates/geyserite-test-harness/tests/compare/known.rs) of what is random or has no order |
| [Live tests](../e2e/README.md) | Players in Rust join a Paper server, build, open chests, ride and die. With every supported version they join, see each other, open a chest and build. A second set plays on a network of servers behind Velocity |
| [Attacks](../e2e/README.md) | Floods, garbage and connections that vanish, while somebody else keeps playing |
| The real game | Bedrock 26.45 on Android, played on a Paper server by one player. Newer versions, consoles, iOS, Windows and several real players at once have not been tried yet |

## Staying up to date

Geyser and its libraries are submodules in [`upstream`](../upstream). For a new version, the difference between the old
and the new Java source is ported file by file, and the submodule only moves when all of it is there and tested. Code and submodules are
at Geyser 1e292fe20 now, and [PORTING_NEXT_STEPS.md](../PORTING_NEXT_STEPS.md) says what is open.

The supported versions are those of Geyser 2.13.0 at commit [1e292fe20](https://github.com/GeyserMC/Geyser/tree/1e292fe20d4a38bf5230cb49df1ebfa85af50a12).
