# Geyserite repository skills

These skills encode repeatable Geyserite workflows while `AGENTS.md` remains the
authoritative repository policy. Codex discovers them automatically from this
repo-local `.agents/skills` directory.

Detailed former `CLAUDE.md` manuals are maintained under the owning skill's
`references/` directory. Repository `CLAUDE.md` paths symlink to the concise
`AGENTS.md` files for compatibility without duplicating always-loaded content.

| Skill | Use it for |
| --- | --- |
| `$geyser-port-batch` | Implementing a complete upstream Geyser batch and its dependencies |
| `$geyser-analyzer-triage` | Classifying and resolving analyzer findings against the exact pin |
| `$geyser-protocol-parity` | Exact Cloudburst or MCProtocolLib wire/version work |
| `$geyser-equivalence-testing` | Focused, mock, Paper, golden, and real-client verification tiers |
| `$geyser-upstream-audit` | Read-only classification and dependency ordering of an upstream range |
| `$geyser-handoff` | Preserving progress, next steps, validation, commits, and tracking issues |

The skills are intentionally narrow. A typical upstream cycle is:

1. `$geyser-upstream-audit`
2. `$geyser-port-batch`, with `$geyser-protocol-parity` when a dependency moves
3. `$geyser-analyzer-triage`
4. `$geyser-equivalence-testing`
5. `$geyser-handoff`

Implicit invocation is enabled, but explicit `$skill-name` invocation is useful
when a request could reasonably match more than one workflow.
