---
name: geyser-handoff
description: Preserve completed Geyserite work and remaining porting knowledge in the repository handoff and optionally a GitHub issue. Use when explicitly asked to save context, close a session, file next steps, or prepare a continuation handoff. Do not commit, push, or create issues without explicit authorization.
---

# Geyser handoff

Create a durable, evidence-backed continuation record without relying on chat
history.

## Required context

Read completely:

1. `../../../AGENTS.md`
2. `../../../PORTING_NEXT_STEPS.md` when it exists
3. [Upstream source workflow](../geyser-upstream-audit/references/upstream-source-workflow.md)
4. [Port analyzer guide](../geyser-analyzer-triage/references/port-analyzer-guide.md)

Work single-agent. Preserve unrelated worktree changes.

## Collect current evidence

Record:

- Current branch, HEAD, upstream tracking state, and uncommitted files
- Geyser and relevant dependency submodule pins
- The coherent upstream target or range actually implemented
- Commits landed, including mixed-scope or attribution caveats
- Exact validation commands and outcomes
- Mock packet count/timing when available
- Whether `extract --check`, `parity` and `sync:check` passed, and what is open in `sync:plan`
- Real Paper, Xbox-authenticated, and golden-replay verification status
- Known blockers, source paths, dependency order, and resource coupling

Do not repeat stale agent claims when the current repository can verify them.
Distinguish committed source, generated reports, local-only changes, and pushed
remote state.

## Update the repository handoff

Maintain `PORTING_NEXT_STEPS.md` as the canonical record. Include:

1. Scope and exact pins
2. What landed, grouped by subsystem
3. Representative commit links
4. Integrated validation evidence
5. Analyzer state and pin/source caveats
6. Prioritized next work with concrete files and dependencies
7. Completion criteria for the next session

Remove claims that later work superseded. Do not call the port complete while the
analyzer, pin criteria, or required verification tiers remain incomplete.

## GitHub issue

Only when explicitly authorized:

1. Search open issues for an existing continuation tracker.
2. Create one issue or update the existing one; do not create duplicates.
3. Link the committed handoff as the canonical detail instead of pasting an
   unmaintainable transcript.
4. Include a concise checklist, verified state, outstanding verification tiers,
   and Standalone-only constraints.
5. Verify the issue title, body, state, and URL after writing it.

## Commit and push

Only when explicitly authorized, stage the handoff and deliberate supporting
files - not unrelated source or incidental analyzer churn. Run `git diff --check`,
commit with a documentation subject, push normally, and verify local/remote
tracking. Report clickable document, commit, and issue links plus any remaining
local modifications.

## Report contents

Report exact commands and outcomes, analyzer state, upstream/dependency SHAs,
remaining blockers, commit SHA, and whether work is local or pushed.
