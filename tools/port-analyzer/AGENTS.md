# Port analyzer instructions

The analyzer is porting evidence, not a scoreboard to manipulate.

- Run it fresh before choosing port work and after implementing a batch.
- Record the exact Geyser and dependency pins used by the analysis. Results from a
  newer Java checkout do not prove gaps in an older declared target.
- Classify findings by reading Java and Rust behavior: genuine gap, missing
  dependency, consolidated implementation, architecture replacement, Standalone
  exclusion, post-target source, or correct simple return.
- Fix real behavior or analyzer mapping/detection logic. Never hide TODOs, rename
  truthful findings, add fake headers, or create empty shells.
- LOW/MEDIUM stub findings require review, not automatic implementation. HIGH
  findings block a complete-port claim.
- Treat generated `output/` files as deliberate checkpoints. Do not mix incidental
  report churn into unrelated commits.

Use `$geyser-analyzer-triage` for the complete workflow. Its detailed guide is
`../../.agents/skills/geyser-analyzer-triage/references/port-analyzer-guide.md`.
`CLAUDE.md` aliases this concise file.
