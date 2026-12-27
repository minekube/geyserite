# Porting: where we are

Last updated: 2026-12-27

Geyserite ports Geyser Standalone completely up to `d34130ba123c4a6e9a3b7bde2c8180faf1b56f7e` (2.13.0, Java 26.4, Bedrock up to
26.45). The pins in `upstream/` say the same. Only Standalone, `core/` and the parts of `api/` that it needs are in scope, no
other platforms.

## What shows it

- `bun run sync:check`: every file that Geyser and its libraries changed is ported, or has a reason why it isn't.
- `cargo test --workspace`, with the answers of the Java Geyser of this commit in `crates/geyserite-core/tests/oracle/`.
- A round with the real client (Bedrock 26.45) on Paper 26.4.1, next to the same Java Geyser, on 27 December 2026. It found no
  difference that counts as a bug.

What differs on purpose is in `known.tsv` next to those answers, with the reason, and what has no answer in `silent.tsv`.

## Open

- `bun run parity` lists differences in single methods that nobody has read yet. None of them is a known gap.
- The real client has not seen: the end credits, a view distance chosen in the game, several players together, slow lines.
- `GEYSER_LISTEN_COUNT` over 1 has not spread real clients yet.
- Text that no vanilla server sends is accepted where Adventure 5 refuses the packet: an NBT text with both `plain` and
  `interpret`, a link that is no address, a page below 1, a player head with an impossible name.
- `Geyser` is still one global instance (`crates/geyserite-core/src/geyser.rs`), so a test can't have two of them.

## The next version of Geyser

Start with `bun run sync:status` in `tools/port-analyzer`. The whole way up to moving the pins is in
[upstream-source-workflow.md](.agents/skills/geyser-upstream-audit/references/upstream-source-workflow.md).
After it, `tools/java-oracle` needs the new build of Geyser, see its README.
