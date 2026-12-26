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
| `$geyser-equivalence-testing` | Tests, players on a real Paper server, the comparison with Java Geyser, real clients |
| `$geyser-performance` | Memory, processor time and latency: measuring, and what was tried before |
| `$geyser-teamwork` | Several agents at the same time: areas, reviews, merges, frozen states, shared machines |
| `$geyser-upstream-audit` | Read-only classification and dependency ordering of an upstream range |

The skills are intentionally narrow. A typical upstream cycle is:

1. `$geyser-upstream-audit`
2. `$geyser-port-batch`, with `$geyser-protocol-parity` when a dependency moves
3. `$geyser-analyzer-triage`
4. `$geyser-equivalence-testing`

What the work so far has taught is in the references: [porting lessons](geyser-port-batch/references/porting-lessons.md),
[what a test proves](geyser-equivalence-testing/references/what-a-test-proves.md),
[a test with the real client](geyser-equivalence-testing/references/real-client-test.md),
[measuring](geyser-performance/references/measuring.md) and [what was tried](geyser-performance/references/tried.md).
A new lesson goes there: the rule, the reason and one real case. Leave out names of people, servers and customers,
addresses, and commit hashes, which can change if the history is rewritten.

Implicit invocation is enabled, but explicit `$skill-name` invocation is useful
when a request could reasonably match more than one workflow.
