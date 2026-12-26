---
name: geyser-upstream-audit
description: Audit a Geyser upstream commit range without implementing it. Use to classify changed Java files, dependency bumps, resource coupling, Standalone relevance, and ordered Rust port batches. Do not modify source, pins, issues, or remote state unless separately requested.
---

# Geyser upstream audit

Produce a source-evidenced, implementation-ready plan for an upstream range.

## Required context

Read completely:

1. `../../../AGENTS.md`
2. [Upstream source workflow](references/upstream-source-workflow.md)

Read relevant subsystem references only after the changed-file classification is
known.

Work single-agent. This is read-only: do not edit Rust, update pins, commit, push,
or create external issues.

## Resolve the range

Run `bun run sync:plan` in `tools/port-analyzer` (`--from`, `--to`). It resolves the target and the commit of
every dependency, leaves out what isn't Standalone, maps the changed methods to our files and orders the
batches. Then check what it can't know:

1. The target descends from the pin: `git merge-base --is-ancestor <pin> <target>`.
2. Every row that says "not found", and other changes in `gradle/libs.versions.toml`.
3. Files under "No work" whose reason looks wrong for this change.

## Classify changed files

Read the diff of each open file of the plan and its target content, then classify it as:

- Standalone/core behavior to port
- Core-required API/type work
- External protocol or mapping prerequisite
- Resource-coupled behavior
- Already implemented/consolidated in Rust
- Superseded within the audited range
- Platform-only exclusion
- Test/build/metadata-only with no Rust runtime equivalent

Never classify a class as plugin-only merely because an API/event exposes it.
Trace whether Standalone core constructs or consumes the behavior.

## Refine the batches

Keep the order of the plan unless the source proves it wrong. Add to each batch what the plan doesn't have:
missing models, resources that must land with it, the call sites that make it reachable, files that
two batches share, and the tests that prove the behavior.

## Output

Lead with ancestry and dependency-pin findings. Then provide a prioritized table
of batches, followed by explicit exclusions, already-covered behavior, resource
coupling, validation needs, and pin-advance criteria. Cite repository paths and
SHAs. Clearly label inferences.
