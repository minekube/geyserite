# Java packet capture agent (disabled)

This legacy agent is intentionally fail-closed. Its former implementation
persisted complete packet payloads, including login and identity material, and
therefore cannot produce a CI or shareable artifact.

Both `premain` and `recordPacket` abort before creating an output file. The
checked-in generated classes/JAR have been removed. Do not restore or run an old
JAR from Git history.

A replacement must implement the metadata-only trace-v2 contract and scanner in
[what a trace may contain](../../crates/geyserite-debug/README.md#what-a-trace-may-contain) before this tool
can be re-enabled.
