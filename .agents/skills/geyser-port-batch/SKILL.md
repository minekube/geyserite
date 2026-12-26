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
3. `../../../PORTING_NEXT_STEPS.md` when it exists

Read [the repository development guide](references/repository-development-guide.md)
when the batch needs the broader repository map, historical porting examples,
capture setup, or troubleshooting detail. For protocol dependency changes, read
only the relevant guide under
`../geyser-protocol-parity/references/`. For analyzer or E2E details, use those
skills and their references instead of loading every manual.

Work single-agent. Do not spawn or delegate to subagents. Preserve unrelated dirty
worktree changes and never stage them with the batch.

## Establish the batch

1. From `upstream/GeyserMC/Geyser`, fetch `origin` without pulling or checking out.
2. Record the pinned SHA, tracked branch, proposed target SHA, and ancestry result.
3. Use a coherent descendant as the target. For a large gap, stop at a dependency
   bump or a reviewable feature boundary.
4. Diff dependency declarations across the entire range:

   ```bash
   git diff <pin>..<target> -- gradle/libs.versions.toml build.gradle.kts
   ```

5. If Geyser changes a Cloudburst Protocol, MCProtocolLib, mappings, or auth
   dependency, port that exact dependency gap first from its pinned source.
6. List and classify the net changed files. Include `core/`, core-required `api/`,
   and `bootstrap/standalone/`. Exclude other platform bootstraps.
7. Diff by file and read the full target Java file. Do not replay superseded
   intermediate implementations commit by commit.

State the selected range, dependency findings, scope exclusions, and expected Rust
files before implementation.

## Implement

For every selected Java file:

1. Read the exact Java implementation and every directly required dependency.
2. For external types, read the exact source revision Geyser declares. Never
   implement from wiki.vg, minecraft.wiki, or remembered wire specifications.
3. Port the final behavior, data model, error handling, and runtime call sites.
   After a change of the mappings in `resources/`, write the tables in
   `crates/geyserite-core/tables/` that are made from them, and commit both together:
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
4. `bash e2e/auto-client/converge.sh --mock` for protocol, login, registry,
   resource-pack, inventory, entity, world, or session changes.
5. From `tools/port-analyzer`, run `bun run extract` and then
   `bun run extract --check`.

Treat analyzer failures as evidence. Fix missing behavior or analyzer recognition;
never rename truthful findings to hide them. Commit analyzer snapshots deliberately
as their own checkpoint or with the completed pin batch, never as incidental churn.

Move an upstream submodule pin only after the full contiguous range represented by
that pin is implemented and verified. Commit with `port: <area> - <what>` and keep
the source changes, required resource changes, dependency pins, and Geyser pin
reviewable. Never advance the pin past unfinished or excluded core behavior.

## Handoff

Report:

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
