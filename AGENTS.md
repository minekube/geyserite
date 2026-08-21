# Geyserite agent instructions

Geyserite is a Rust port of GeyserMC/Geyser, translating Minecraft Bedrock
clients to Java Edition servers.

## Scope

Port Standalone mode only:

- Port `core/`, core-required `api/`, and `bootstrap/standalone/` behavior.
- Do not port Spigot/Paper, BungeeCord, Velocity, Fabric, NeoForge, ViaProxy, or
  other platform integration code.
- Shared API types that core consumes remain in scope even when they enumerate
  multiple platforms.

## Non-negotiable rules

- The exact upstream Java source is the implementation truth. Read it before
  writing Rust. For external behavior, read the exact Cloudburst Protocol,
  MCProtocolLib, mappings, or MinecraftAuth revision Geyser declares.
- Never implement from wiki.vg, minecraft.wiki, remembered wire formats, or a
  guessed API contract.
- Port required dependencies completely. Large prerequisites are not a reason to
  skip a selected feature or create a reduced model.
- Do not leave placeholders, silent `None`/`Default` returns, incomplete branches,
  ignored behavior, or comments that disguise unfinished work. A real dependency
  blocker must be explicit and prevents claiming completion.
- Do not game the port analyzer. Fix missing behavior or analyzer recognition;
  never rename truthful findings or add `Ported from:` headers where behavior does
  not exist.
- Preserve unrelated worktree changes. Stage and commit only the current task.
  Never use destructive Git commands to clean shared work.
- Work single-agent. Do not spawn or delegate to subagents.

## Workflow skills

Use the matching repository skill for procedural detail:

- `$geyser-upstream-audit`: read-only upstream range classification and dependency
  ordering.
- `$geyser-port-batch`: implement a complete upstream range, Java file batch, or
  analyzer-selected feature.
- `$geyser-protocol-parity`: exact Cloudburst/MCProtocolLib packet, codec, model,
  ID, and version-boundary work.
- `$geyser-analyzer-triage`: classify and resolve ready files, actionable comments,
  missing headers, and stub findings.
- `$geyser-equivalence-testing`: focused tests, workspace checks, mock convergence,
  Paper, golden replay, and real-client verification.
- `$geyser-handoff`: preserve commits, pins, validation, next steps, and tracking
  issues when explicitly requested.

The skill index is `.agents/skills/README.md`. Detailed manuals live in each
skill's `references/` directory and are loaded only when that workflow needs
them. `CLAUDE.md` files symlink to the concise `AGENTS.md` instructions for tool
compatibility; they are not the detailed manuals.

## Source and pin integrity

- Upstream submodules are read-only references. Fetch to inspect; do not pull or
  edit their source.
- The Geyser pin represents a completely ported contiguous state. Do not advance
  it until all in-scope behavior and required dependency revisions through that
  target pass validation.
- Diff large gaps by net file changes and read the full target files. Do not replay
  superseded intermediate implementations commit by commit.
- Geyser dependency declarations determine when Cloudburst Protocol,
  MCProtocolLib, mappings, and auth changes enter scope.

## Implementation quality

- Port runtime call sites as well as types and parsers; code that cannot be
  reached is not a complete feature.
- Preserve field order, IDs, state transitions, conditionals, limits, resource
  coupling, and version gates from source.
- Add the exact Java origin header to the Rust file containing the implementation:

  ```rust
  //! Short module description.
  //!
  //! Ported from: org/geysermc/geyser/path/Source.java
  //! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/path/Source.java
  ```

- Tests must execute observable behavior, bytes, state, output, or failure modes.
  Source greps and textual implementation snapshots are not behavioral proof.

## Validation and delivery

Use the relevant skill to select the complete validation ladder. At minimum, run
focused tests and `cargo check --workspace`. Run mock convergence after protocol,
login, registry, resource-pack, session, inventory, entity, or world changes. Run
the port analyzer before and after porting work and treat a nonzero check honestly.

Commit completed ports as `port: <area> - <what>`. Report exact commands and
outcomes, analyzer state, upstream/dependency SHAs, remaining blockers, commit SHA,
and whether work is local or pushed. Do not claim real Paper, Xbox-authenticated,
or golden-file parity unless that exact tier ran successfully.
