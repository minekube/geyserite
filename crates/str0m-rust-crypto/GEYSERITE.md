# Our copy of str0m-rust-crypto

This is release 0.7.0 of <https://github.com/algesten/str0m> (`crypto/rust-crypto` in commit
5f2183ce7c67117cd1960dfeb11bed11fc188b66, MIT or Apache-2.0) as published on crates.io, without what a
build does not need. `[patch.crates-io]` in the workspace makes str0m use it.

Changed here: `src/certificate.rs` makes the certificates with ring, which Geyserite has anyway. Before, `dimpl` made
them with aws-lc-rs. Building that C library took a tenth of the processor time for all tests, and nothing else used it.
The certificates are the same: the function is the one of `dimpl` 0.9.0 (MIT or Apache-2.0, the same author).

It is no member of the workspace. Its tests: `cargo test --manifest-path crates/str0m-rust-crypto/Cargo.toml`

It can go once a release has an option to do without aws-lc-rs.
