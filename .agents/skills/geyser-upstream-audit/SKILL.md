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
3. `../../../PORTING_NEXT_STEPS.md` when it exists

Read relevant subsystem references only after the changed-file classification is
known.

Work single-agent. This is read-only: do not edit Rust, update pins, commit, push,
or create external issues.

## Resolve the range

1. Fetch Geyser `origin` without pull or checkout.
2. Record the current pin, requested target, tracked branch, and merge-base.
3. Verify whether the target descends from the pin. If it lies on a parallel
   branch, identify the merge commit that makes a coherent reachable boundary.
4. Use ancestry-path history only for orientation. Audit net file differences,
   not intermediate states.
5. Diff `gradle/libs.versions.toml`, build files, mappings/resource gitlinks, and
   integrated-pack assets first. Map every changed dependency to its exact
   upstream repository and required revision.

## Classify changed files

For each net-changed Java file, read its target content and dependencies, then
classify it as:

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

## Build the dependency order

Group files by cohesive runtime feature, not by arbitrary size. For each group,
record:

- Java files and commit range
- Current Rust equivalents and missing models
- External dependency revisions
- Resource files that must land with it
- Runtime call sites that make it reachable
- Tests needed for behavioral proof
- Files shared with other groups
- Whether completing it permits a truthful pin advance

Order batches by actual dependencies. Do not recommend easier unrelated files to
avoid required infrastructure.

## Output

Lead with ancestry and dependency-pin findings. Then provide a prioritized table
of batches, followed by explicit exclusions, already-covered behavior, resource
coupling, validation needs, and pin-advance criteria. Cite repository paths and
SHAs. Clearly label inferences.
