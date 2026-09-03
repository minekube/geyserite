# End-to-end testing instructions

- Use offline authentication for ordinary automated testing. Paper must use
  `online-mode=false`; do not involve Xbox/Microsoft authentication unless the
  user explicitly requests and authorizes that tier.
- Start with focused behavioral tests and workspace checks, then run
  `bash e2e/auto-client/converge.sh --mock` for login/runtime changes.
- Mock convergence proves the automated Bedrock join path only. It does not prove
  real Paper behavior, Xbox authentication, or exact Java Geyser packet parity.
- Golden replay must use a current Java Geyser capture with matching protocol
  versions and all four directions. Never use Geyserite output as the golden
  reference.
- M0 has no active CI-eligible golden. Protocol-898 fixtures are quarantined;
  never restore or upload them. Automated artifacts must satisfy the root
  `CAPTURE_ARTIFACT_POLICY.md` metadata-only trace-v2 boundary.
- Use bounded timeouts, avoid occupied ports, clean up clients/processes/containers,
  and retain diagnostic artifacts on failure.
- Diagnose the first missing or malformed packet from logs and source. Do not mask
  failures with sleeps, swallowed errors, or looser assertions.

Use `$geyser-equivalence-testing` for tier selection, convergence, golden replay,
and reporting. Its detailed guide is
`../.agents/skills/geyser-equivalence-testing/references/e2e-guide.md`.
`CLAUDE.md` aliases this concise file.
