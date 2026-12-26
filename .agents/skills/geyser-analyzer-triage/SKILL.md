---
name: geyser-analyzer-triage
description: Triage Geyserite port-analyzer ready files, actionable comments, missing headers, stub findings, and parity findings (Java methods against their port) against the exact upstream pin. Use when extract reports debt, readyToPort looks stale, or analyzer false positives need correction. Do not use to suppress findings without source evidence.
---

# Geyser analyzer triage

Turn analyzer output into an evidence-backed porting queue and correct genuine
recognition errors without gaming the checks.

## Required context

Read completely:

1. `../../../AGENTS.md`
2. [Port analyzer guide](references/port-analyzer-guide.md)
3. [Upstream source workflow](../geyser-upstream-audit/references/upstream-source-workflow.md)

Work single-agent and preserve unrelated changes.

## Refresh and record provenance

1. Record the root commit and every relevant upstream submodule SHA.
2. In `tools/port-analyzer`, run `bun install` and `bun run extract`.
3. Capture the stats from `dependencies.json`, `actionable.json`, `porting.json`,
   and `stubs.json`.
4. Check whether the analyzer's Java source pin matches the target being claimed.
   Never interpret results from one Java revision as proof about another.

5. Run `bun run parity`. New findings and differences of registered packets come first, then those of
   `data/unread.json` for the classes you work on: `bun run parity <Class>`.

## Classify findings

For every selected ready file or HIGH finding, read the exact Java source and the
candidate Rust implementation. Assign exactly one classification:

- **Missing behavior**: Java has reachable Standalone/core logic absent in Rust.
- **Missing dependency**: the file is not truly ready because an internal or
  external dependency model is absent.
- **Consolidated implementation**: Rust implements the behavior in a differently
  shaped module and analyzer mapping/header recognition is incomplete.
- **Architecture replacement**: tokio, rak-rs, serde, or another Rust subsystem
  implements the behavior through a different boundary.
- **Out of Standalone scope**: platform integration only.
- **Post-target source**: the Java file does not exist in the declared target.
- **Correct simple return**: the return matches Java, a trait default, or an
  intentional architecture boundary and needs truthful documentation.

Do not classify from filenames, comments, or analyzer output alone. Cite the Java
and Rust files plus the concrete behavior that supports the classification.

## Resolve correctly

- For missing behavior or dependencies, port them completely and add behavioral
  tests. Use `$geyser-port-batch` when the resolution becomes an implementation
  batch.
- For consolidated implementations, update exact `Ported from:` headers or the
  analyzer's mapping/dependency logic. Put headers only in files that contain the
  actual behavior.
- For architecture replacements or Standalone exclusions, update analyzer rules
  only when the classification applies generally and is backed by source evidence.
- For a parity finding that is no gap, add an entry to `data/explained.json`. Its reason says what Java does and where
  Rust does it, or why Standalone never gets there. A gap that can't be ported now gets an entry with `gap`.
  Never use `--accept-new` to get rid of findings that a batch has caused.
- For correct simple returns, document why they match Java or the replacement
  architecture. Do not add performative comments solely to change severity.
- Never rename TODOs, remove truthful warnings, add fake headers, or create empty
  shells to make reports green.

## Validate and report

Run `bun run extract` after changes, inspect the changed reports, then run
`bun run extract --check`. Also run focused tests and `cargo check --workspace`
for source or analyzer-code changes.

Report a table with: finding, Java evidence, Rust evidence, classification,
resolution, tests, and whether it blocks the declared upstream pin. Separate
global backlog from findings introduced or resolved by the current batch.
