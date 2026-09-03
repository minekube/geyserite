# Quarantined protocol-898 capture set

This directory is a ledger, not an artifact store. The raw files were removed
from the active Git tree because they can contain authentication, identity,
skin, chat, address, and server-controlled values. Do not restore or upload them.

`manifest.json` records their hashes and why they cannot serve as CI evidence.
The `legacy-tests/` sources are retained only to guide the future trace-v2/M2
migration; Cargo does not discover nested integration-test sources.

Recovery from Git history is reserved for an explicitly authorized security or
migration investigation in an isolated local environment. Never recover them in
CI or with personal credentials present.
