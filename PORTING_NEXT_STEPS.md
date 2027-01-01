# Porting: where we are

Last updated: 2027-01-01

Geyserite ports Geyser Standalone completely up to `790631a065dc7b0d0e4a835d376bbf21311547f3` (2.13.0, Java 26.4, Bedrock up to
26.45). The pins in `upstream/` say the same. Only Standalone, `core/` and the parts of `api/` that it needs are in scope, no
other platforms.

## What shows it

- `bun run sync:check`: every file that Geyser and its libraries changed is ported, or has a reason why it isn't.
- `cargo test --workspace`, with the answers of the Java Geyser `2dd80243a` in `crates/geyserite-core/tests/oracle/`. Only its
  NeoForge mod has changed since.
- A round with the real client (Bedrock 26.45) on Paper 26.4.1, next to Java Geyser `d34130ba1`, on 27 December 2026. It found
  no difference that counts as a bug. The two commits since then changed item tags for recipes, and the particles of dust,
  enchanting tables, critical hits and totems. No real client saw them yet.

What differs on purpose is in `known.tsv` next to those answers, with the reason, and what has no answer in `silent.tsv`.

## Open

- `bun run parity` lists differences in single methods that nobody has read yet. None of them is a known gap.
- The real client has not seen: the end credits, a view distance chosen in the game, several players together, slow lines.
- `GEYSER_LISTEN_COUNT` over 1 has not spread real clients yet.
- `Geyser` is still one global instance (`crates/geyserite-core/src/geyser.rs`), so a test can't have two of them.

## The next version of Geyser

Start with `bun run sync:status` in `tools/port-analyzer`. The whole way up to moving the pins is in
[upstream-source-workflow.md](.agents/skills/geyser-upstream-audit/references/upstream-source-workflow.md).
After it, `tools/java-oracle` needs the new build of Geyser, see its README.
