---
name: geyser-port-batch
description: Port a Geyser upstream commit range, Java file batch, or feature completely into Geyserite Standalone. Use for requests to sync, port, continue upstream work, or implement analyzer-selected Java files. Do not use for read-only audits or test-only verification.
---

# Geyser port batch

Port one coherent upstream batch completely while keeping submodule pins truthful.

## Required context

Before changing code, read:

1. `../../../AGENTS.md`
2. [Upstream source workflow](../geyser-upstream-audit/references/upstream-source-workflow.md)
3. [Porting lessons](references/porting-lessons.md): what went wrong before, and how to avoid it

[Where Java code belongs](references/repository-development-guide.md) has the map of the repository. For protocol dependency changes, read
only the relevant guide under
`../geyser-protocol-parity/references/`. For analyzer or E2E details, use those
skills and their references instead of loading every manual.

Work single-agent. Do not spawn or delegate to subagents. Preserve unrelated dirty
worktree changes and never stage them with the batch.

## Establish the batch

1. In `tools/port-analyzer`, run `bun run sync:plan` and take the first batches that are open. Dependencies
   come before the code that uses them. For a large range stop after a batch, not in the middle of one.
2. Read the whole target file of each entry, not only its diff:
   `git -C upstream/GeyserMC/Geyser show <target>:<path>`.
3. `bun run parity <Class> --map` shows which Rust function belongs to each Java method, what isn't mentioned
   in Rust, and how the port is proven.

State the batches and the expected Rust files before the implementation.

## Implement

For every selected Java file:

1. Read the exact Java implementation and every directly required dependency.
2. For external types, read the exact source revision Geyser declares. Never
   implement from wiki.vg, minecraft.wiki, or remembered wire specifications.
3. Port the final behavior, data model, error handling, and runtime call sites.
   Update resources with `bun run sync:resources --write`, never by hand. After a change of the mappings write the
   tables in `crates/geyserite-core/tables/` as well, and commit both together:
   `GEYSERITE_WRITE_TABLES=1 cargo test -p geyserite-core --lib table_fits`. Repeat it until it passes.
4. Port all newly required dependencies, even when they are large.
5. Add the exact `Ported from:` header to the Rust file containing the behavior.
   Do not claim Java files from unrelated `mod.rs` files.
6. Add behavioral tests at the narrowest executable boundary. Tests must assert
   observable behavior, wire bytes, state, or output - not source-code strings.
7. Do not leave placeholders, silent defaults, incomplete branches, or comments
   that disguise unfinished work. A blocked dependency is explicit and prevents
   claiming the target complete.

## Validate and land

Run validation in this order:

1. Focused tests for each changed subsystem.
2. `cargo check --workspace`.
3. `cargo test --workspace` when the batch changes shared runtime behavior.
4. `cargo test -p geyserite-test-harness --test live` for protocol, login, registry, resource-pack, inventory, entity,
   world, or session changes. It needs Docker.
5. The comparison with Java Geyser for the scenarios that touch the change, see `$geyser-equivalence-testing`.
6. From `tools/port-analyzer`: `bun run extract --check`, `bun run parity`, and `bun run parity --since HEAD` before the
   commit, which lists what the change has taken away from ports that were there.
7. `bun run sync:done <batch>` for what is ported, committed with the port. It refuses files that no
   Rust file names: add the header, or give the reason for one file with `--because`.

Treat analyzer failures as evidence. Fix missing behavior or analyzer recognition;
never rename truthful findings to hide them.

Move the submodule pins only with `bun run sync:pin`, after the range is verified. Commit with `port: <area> - <what>` and keep
the source changes, required resource changes, dependency pins, and Geyser pin
reviewable. Never advance the pin past unfinished or excluded core behavior.

## Report

What is open and done is in `tools/port-analyzer/data/`, for whoever goes on: `bun run sync:status` shows it. Don't write
a second list. Report:

- Pinned and target SHAs
- Dependency revisions inspected or moved
- Java files and Rust equivalents
- Behavior and resources added
- Tests and exact outcomes
- Analyzer outcome
- Remaining blockers that prevent advancing the pin
- Commit SHA and push state

## Origin header template

Add the exact Java origin header to the Rust file containing the implementation:

```rust
//! Short module description.
//!
//! Ported from: org/geysermc/geyser/path/Source.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/path/Source.java
```
