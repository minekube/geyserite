# Geyserite agent instructions

## Scope

Port Standalone mode only:

- Port `core/`, core-required `api/`, and `bootstrap/standalone/` behavior.
- Do not port Spigot/Paper, BungeeCord, Velocity, Fabric, NeoForge, ViaProxy, or
  other platform integration code.
- `plugins/` is not a port. It is our own thin wrapper in Java, which starts the
  Geyserite binary next to Paper, Velocity or Fabric. Keep it thin: what
  translates or talks to players belongs in Rust. `plugins/README.md` has its rules.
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
- `$geyser-equivalence-testing`: focused tests, workspace checks, players on a real
  Paper server, comparison with the original, and real clients.
- `$geyser-performance`: measure and reduce memory, processor time and latency.
- `$geyser-teamwork`: split, review and merge work of several agents.

The skill index is `.agents/skills/README.md`. Detailed manuals live in each
skill's `references/` directory and are loaded only when that workflow needs
them.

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
- Add the exact Java origin header to the Rust file containing the implementation;
  the template is in `.agents/skills/geyser-port-batch/SKILL.md`.
- Tests must execute observable behavior, bytes, state, output, or failure modes.
  Source greps and textual implementation snapshots are not behavioral proof.

## What has cost the most time

Each of these happened. The files below `.agents/skills/` have the cases and what to do.

- A rule guessed from a name or a recording instead of read in Java
  (`geyser-port-batch/references/porting-lessons.md`).
- A lock guard in the arguments of a call: it lives until the call is over, and
  what is called may want the same lock. Take the value out in a `let` first.
- A limit that counts entries instead of bytes, or that ends the wrong player.
- The random order of a Rust hash map on the wire, or Java's order ignored where
  it decides something.
- A test that compares nothing, or that fails when the machine is busy. Put a
  mistake in and see it fail
  (`geyser-equivalence-testing/references/what-a-test-proves.md`).
- A merge without a conflict that still lost something, such as a second match arm
  for the same packet (`geyser-teamwork/SKILL.md`).
- A number for memory or time from a scene that no server has, or without the
  pages of files (`geyser-performance/references/measuring.md`).

If you learn something of this kind, add it there: the rule, the reason, and the case,
in a few lines. No diary, and nothing private.

## Working next to others

- Edit only in your own worktree. No `git stash`, its list is shared by all of them.
- Commit as you go, skip no hooks, and push only what you were asked to push.
- One build at a time, only the crates you changed. Delete your `target` at the end.
- End only processes you started, by their id. Never `pkill` or `killall`.
- Say what you ran, what you only read, and what you didn't look at.

## Validation and delivery

Use the relevant skill to select the complete validation ladder; the minimum
ladder is in `.agents/skills/geyser-equivalence-testing/SKILL.md`. Treat a nonzero
analyzer check honestly.

Commit completed ports as `port: <area> - <what>`. Report contents are listed in
`.agents/skills/geyser-port-batch/SKILL.md`. Do not claim real Paper, Xbox-authenticated,
or packet parity with the original unless that exact tier ran successfully.
