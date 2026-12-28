# Where Java code belongs in this repository

| Java | Rust |
|---|---|
| Geyser `core/` | `crates/geyserite-core/`, mostly with the same directories |
| Geyser `api/` | `crates/geyserite-api/` |
| Geyser `bootstrap/standalone/` | `crates/geyserite-standalone/` |
| Cloudburst Protocol | `crates/bedrock-protocol-rs/`, NBT in `crates/bedrock/nbtx/` |
| Cloudburst Network | `crates/rak-rs/`, a fork of a Rust library, and `crates/bedrock-protocol-rs/` |
| MCProtocolLib | `crates/geyserite-protocol-java/` |
| MinecraftAuth | `crates/geyserite-minecraft-auth/`, and only there, as it is under the LGPL |
| adventure | `crates/geyserite-core/src/translator/text.rs` and `src/text/` |

`bun run parity <Class> --map` in `tools/port-analyzer` finds the exact file and function.

## Patterns

- Read a port that is similar before you write a new one, such as another translator of the same direction.
- `@Nullable` is an `Option`. An exception is a `Result`, or an early return that says in the log what Java says.
- A class with subclasses is a trait with `inherit!()` for entities, and an `enum` with a `match` where Java
  looks something up by its class or annotation.
- `GeyserSession` is shared: keep a lock only as long as you need it, and never across a packet that you send.
- Port a class that others need before them, however large it is. Don't pick files because they are easy.
- Test one thing at a time while you work: `cargo test -p geyserite-core --lib some_test`. `docs/building.md` says
  how builds stay fast.

If a Java file is missing, the submodules are: `git submodule update --init --recursive`.
